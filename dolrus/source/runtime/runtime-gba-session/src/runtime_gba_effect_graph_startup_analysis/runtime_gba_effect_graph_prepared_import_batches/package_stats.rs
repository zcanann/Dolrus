use emulation_gba_machine::{
    GbaMachineArm7tdmiPreparedBlockMemoryEntryImport, GbaMachineArm7tdmiPreparedControlEntryImport, GbaMachineArm7tdmiPreparedMemoryEntryKind,
    GbaMachineArm7tdmiPreparedRegisterEntryImport,
};

const PREPARED_PACKAGE_SELECTION_INSTRUCTION_BUDGET: u64 = 256 * 1024;
const PREPARED_PACKAGE_BACKEND_OWNED_MEMORY_SELECTION_INSTRUCTION_BUDGET: u64 = PREPARED_PACKAGE_SELECTION_INSTRUCTION_BUDGET / 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct RuntimeGbaEffectGraphPreparedPackageCandidate {
    has_register_imports: bool,
    has_block_memory_imports: bool,
    has_backend_owned_memory_imports: bool,
    has_self_contained_block_memory_imports: bool,
    has_control_imports: bool,
    has_dynamic_exit: bool,
    instruction_count: u64,
}

impl RuntimeGbaEffectGraphPreparedPackageCandidate {
    pub(super) fn from_import_slices(
        static_prepared_register_entry_imports: &[GbaMachineArm7tdmiPreparedRegisterEntryImport],
        static_prepared_block_memory_entry_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
        static_prepared_control_entry_imports: &[GbaMachineArm7tdmiPreparedControlEntryImport],
    ) -> Option<Self> {
        let has_register_imports = !static_prepared_register_entry_imports.is_empty();
        let has_block_memory_imports = !static_prepared_block_memory_entry_imports.is_empty();
        let has_backend_owned_memory_imports = static_prepared_block_memory_entry_imports
            .iter()
            .copied()
            .any(prepared_block_memory_entry_import_has_backend_owned_memory);
        let has_self_contained_block_memory_imports = static_prepared_block_memory_entry_imports
            .iter()
            .copied()
            .all(prepared_block_memory_entry_import_is_self_contained);
        let has_control_imports = !static_prepared_control_entry_imports.is_empty();
        if !has_register_imports && !has_block_memory_imports && !has_control_imports {
            return None;
        }
        let has_dynamic_exit = static_prepared_register_entry_imports
            .iter()
            .any(|entry_import| entry_import.exit_contract().has_dynamic_exit())
            || static_prepared_block_memory_entry_imports
                .iter()
                .any(|entry_import| entry_import.exit_contract().has_dynamic_exit())
            || static_prepared_control_entry_imports
                .iter()
                .any(|entry_import| entry_import.exit_contract().has_dynamic_exit());

        let instruction_count = static_prepared_register_entry_imports
            .iter()
            .map(|entry_import| u64::from(entry_import.op_count()))
            .chain(
                static_prepared_block_memory_entry_imports
                    .iter()
                    .map(|entry_import| u64::from(entry_import.op_count())),
            )
            .chain(
                static_prepared_control_entry_imports
                    .iter()
                    .map(|entry_import| u64::from(entry_import.instruction_count())),
            )
            .max()
            .unwrap_or(0);

        Some(Self {
            has_register_imports,
            has_block_memory_imports,
            has_backend_owned_memory_imports,
            has_self_contained_block_memory_imports,
            has_control_imports,
            has_dynamic_exit,
            instruction_count,
        })
    }

    #[cfg(test)]
    pub(super) const fn from_test_parts(
        has_register_imports: bool,
        has_block_memory_imports: bool,
        has_control_imports: bool,
        instruction_count: u64,
    ) -> Self {
        Self {
            has_register_imports,
            has_block_memory_imports,
            has_backend_owned_memory_imports: has_block_memory_imports,
            has_self_contained_block_memory_imports: false,
            has_control_imports,
            has_dynamic_exit: has_control_imports,
            instruction_count,
        }
    }

    #[cfg(test)]
    const fn from_test_direct_memory_parts(
        has_register_imports: bool,
        instruction_count: u64,
    ) -> Self {
        Self {
            has_register_imports,
            has_block_memory_imports: true,
            has_backend_owned_memory_imports: false,
            has_self_contained_block_memory_imports: false,
            has_control_imports: false,
            has_dynamic_exit: false,
            instruction_count,
        }
    }

    #[cfg(test)]
    const fn from_test_dynamic_direct_memory_parts(
        has_register_imports: bool,
        instruction_count: u64,
    ) -> Self {
        Self {
            has_register_imports,
            has_block_memory_imports: true,
            has_backend_owned_memory_imports: false,
            has_self_contained_block_memory_imports: false,
            has_control_imports: false,
            has_dynamic_exit: true,
            instruction_count,
        }
    }

    #[cfg(test)]
    const fn from_test_self_contained_memory_parts(
        has_dynamic_exit: bool,
        instruction_count: u64,
    ) -> Self {
        Self {
            has_register_imports: false,
            has_block_memory_imports: true,
            has_backend_owned_memory_imports: true,
            has_self_contained_block_memory_imports: true,
            has_control_imports: false,
            has_dynamic_exit,
            instruction_count,
        }
    }

    pub(super) const fn instruction_count(self) -> u64 {
        self.instruction_count
    }

    pub(super) const fn is_memory_package(self) -> bool {
        self.has_block_memory_imports
    }

    const fn has_control_imports(self) -> bool {
        self.has_control_imports
    }

    const fn has_dynamic_exit(self) -> bool {
        self.has_dynamic_exit
    }

    const fn has_local_register_producer(self) -> bool {
        self.has_register_imports
    }

    const fn is_dynamic_self_contained_memory_package(self) -> bool {
        self.has_block_memory_imports && self.has_self_contained_block_memory_imports && self.has_dynamic_exit
    }

    const fn is_dependency_complete_backend_owned_memory_package(self) -> bool {
        self.has_backend_owned_memory_imports && self.is_dependency_complete_memory_package()
    }

    const fn is_dependency_complete_direct_memory_package(self) -> bool {
        self.has_block_memory_imports && !self.has_backend_owned_memory_imports && (self.has_register_imports || self.has_dynamic_exit)
    }

    const fn is_dynamic_direct_memory_package(self) -> bool {
        self.is_dependency_complete_direct_memory_package() && self.has_dynamic_exit
    }

    pub(super) const fn is_dependency_complete_memory_package(self) -> bool {
        self.has_block_memory_imports
            && (self.has_register_imports || self.has_self_contained_block_memory_imports || self.is_dependency_complete_direct_memory_package())
    }
}

fn prepared_block_memory_entry_import_has_backend_owned_memory(entry_import: GbaMachineArm7tdmiPreparedBlockMemoryEntryImport) -> bool {
    matches!(
        entry_import.kind(),
        GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory | GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory
    )
}

fn prepared_block_memory_entry_import_is_self_contained(entry_import: GbaMachineArm7tdmiPreparedBlockMemoryEntryImport) -> bool {
    let layout = entry_import.memory_effect_layout();
    entry_import.kind() == GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory
        && layout.is_known()
        && (layout.is_block_effect() || layout.is_read_effect() && layout.is_write_effect())
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RuntimeGbaEffectGraphPreparedPackageStats {
    package_count: usize,
    register_only_package_count: usize,
    memory_package_count: usize,
    memory_package_with_local_register_producer_count: usize,
    memory_package_without_local_register_producer_count: usize,
    control_only_package_count: usize,
    dynamic_exit_package_count: usize,
    import_instruction_count: u64,
    memory_package_import_instruction_count: u64,
    max_package_import_instruction_count: u64,
    selection_instruction_budget: u64,
    selected_package_count: usize,
    selected_memory_package_count: usize,
    selected_control_package_count: usize,
    selected_dynamic_exit_package_count: usize,
    selected_package_import_instruction_count: u64,
    selected_memory_package_import_instruction_count: u64,
    skipped_dependency_package_count: usize,
    skipped_budget_package_count: usize,
    skipped_budget_import_instruction_count: u64,
}

impl RuntimeGbaEffectGraphPreparedPackageStats {
    pub const fn package_count(self) -> usize {
        self.package_count
    }

    pub const fn register_only_package_count(self) -> usize {
        self.register_only_package_count
    }

    pub const fn memory_package_count(self) -> usize {
        self.memory_package_count
    }

    pub const fn memory_package_with_local_register_producer_count(self) -> usize {
        self.memory_package_with_local_register_producer_count
    }

    pub const fn memory_package_without_local_register_producer_count(self) -> usize {
        self.memory_package_without_local_register_producer_count
    }

    pub const fn control_only_package_count(self) -> usize {
        self.control_only_package_count
    }

    pub const fn dynamic_exit_package_count(self) -> usize {
        self.dynamic_exit_package_count
    }

    pub const fn import_instruction_count(self) -> u64 {
        self.import_instruction_count
    }

    pub const fn memory_package_import_instruction_count(self) -> u64 {
        self.memory_package_import_instruction_count
    }

    pub const fn max_package_import_instruction_count(self) -> u64 {
        self.max_package_import_instruction_count
    }

    pub const fn selection_instruction_budget(self) -> u64 {
        self.selection_instruction_budget
    }

    pub const fn selected_package_count(self) -> usize {
        self.selected_package_count
    }

    pub const fn selected_memory_package_count(self) -> usize {
        self.selected_memory_package_count
    }

    pub const fn selected_control_package_count(self) -> usize {
        self.selected_control_package_count
    }

    pub const fn selected_dynamic_exit_package_count(self) -> usize {
        self.selected_dynamic_exit_package_count
    }

    pub const fn selected_package_import_instruction_count(self) -> u64 {
        self.selected_package_import_instruction_count
    }

    pub const fn selected_memory_package_import_instruction_count(self) -> u64 {
        self.selected_memory_package_import_instruction_count
    }

    pub const fn skipped_dependency_package_count(self) -> usize {
        self.skipped_dependency_package_count
    }

    pub const fn skipped_budget_package_count(self) -> usize {
        self.skipped_budget_package_count
    }

    pub const fn skipped_budget_import_instruction_count(self) -> u64 {
        self.skipped_budget_import_instruction_count
    }

    pub(super) fn from_candidates(candidates: &[RuntimeGbaEffectGraphPreparedPackageCandidate]) -> Self {
        if candidates.is_empty() {
            return Self::default();
        }

        let mut stats = Self {
            selection_instruction_budget: PREPARED_PACKAGE_SELECTION_INSTRUCTION_BUDGET,
            ..Self::default()
        };
        for candidate in candidates {
            stats.record_candidate(*candidate);
        }
        stats.select_candidates(candidates);
        stats
    }

    pub(super) fn selected_candidate_indices(candidates: &[RuntimeGbaEffectGraphPreparedPackageCandidate]) -> Box<[usize]> {
        if candidates.is_empty() {
            return Box::default();
        }

        let mut selected_indices = Vec::new();
        let mut selected_instruction_count = 0_u64;
        let mut handled_candidates = vec![false; candidates.len()];
        select_candidate_indices_by_priority(
            candidates,
            &mut handled_candidates,
            &mut selected_indices,
            &mut selected_instruction_count,
            candidate_is_dynamic_self_contained_memory_priority,
        );
        select_candidate_indices_by_priority_with_selection_limit(
            candidates,
            &mut handled_candidates,
            &mut selected_indices,
            &mut selected_instruction_count,
            candidate_is_dependency_complete_backend_owned_memory_priority,
            PREPARED_PACKAGE_BACKEND_OWNED_MEMORY_SELECTION_INSTRUCTION_BUDGET,
        );
        select_candidate_indices_by_priority(
            candidates,
            &mut handled_candidates,
            &mut selected_indices,
            &mut selected_instruction_count,
            candidate_is_dynamic_direct_memory_priority,
        );
        select_candidate_indices_by_priority(
            candidates,
            &mut handled_candidates,
            &mut selected_indices,
            &mut selected_instruction_count,
            candidate_is_dependency_complete_direct_memory_priority,
        );
        select_candidate_indices_by_priority(
            candidates,
            &mut handled_candidates,
            &mut selected_indices,
            &mut selected_instruction_count,
            candidate_is_dependency_complete_memory_priority,
        );
        select_candidate_indices_by_priority(
            candidates,
            &mut handled_candidates,
            &mut selected_indices,
            &mut selected_instruction_count,
            candidate_is_control_priority,
        );
        select_candidate_indices_by_priority(
            candidates,
            &mut handled_candidates,
            &mut selected_indices,
            &mut selected_instruction_count,
            candidate_is_register_only_priority,
        );

        selected_indices.into_boxed_slice()
    }

    fn record_candidate(
        &mut self,
        candidate: RuntimeGbaEffectGraphPreparedPackageCandidate,
    ) {
        self.package_count = self.package_count.saturating_add(1);
        self.import_instruction_count = self
            .import_instruction_count
            .saturating_add(candidate.instruction_count);
        self.max_package_import_instruction_count = self
            .max_package_import_instruction_count
            .max(candidate.instruction_count);

        if candidate.has_block_memory_imports {
            self.memory_package_count = self.memory_package_count.saturating_add(1);
            self.memory_package_import_instruction_count = self
                .memory_package_import_instruction_count
                .saturating_add(candidate.instruction_count);
            if candidate.has_register_imports {
                self.memory_package_with_local_register_producer_count = self
                    .memory_package_with_local_register_producer_count
                    .saturating_add(1);
            } else {
                self.memory_package_without_local_register_producer_count = self
                    .memory_package_without_local_register_producer_count
                    .saturating_add(1);
            }
        } else if candidate.has_register_imports && !candidate.has_control_imports {
            self.register_only_package_count = self.register_only_package_count.saturating_add(1);
        } else if candidate.has_control_imports && !candidate.has_register_imports {
            self.control_only_package_count = self.control_only_package_count.saturating_add(1);
        }
        if candidate.has_dynamic_exit() {
            self.dynamic_exit_package_count = self.dynamic_exit_package_count.saturating_add(1);
        }
    }

    fn select_candidates(
        &mut self,
        candidates: &[RuntimeGbaEffectGraphPreparedPackageCandidate],
    ) {
        let mut handled_candidates = vec![false; candidates.len()];
        self.select_candidates_by_priority(candidates, &mut handled_candidates, candidate_is_dynamic_self_contained_memory_priority);
        self.select_candidates_by_priority_with_selection_limit(
            candidates,
            &mut handled_candidates,
            candidate_is_dependency_complete_backend_owned_memory_priority,
            PREPARED_PACKAGE_BACKEND_OWNED_MEMORY_SELECTION_INSTRUCTION_BUDGET,
        );
        self.select_candidates_by_priority(candidates, &mut handled_candidates, candidate_is_dynamic_direct_memory_priority);
        self.select_candidates_by_priority(candidates, &mut handled_candidates, candidate_is_dependency_complete_direct_memory_priority);
        self.select_candidates_by_priority(candidates, &mut handled_candidates, candidate_is_dependency_complete_memory_priority);
        self.select_candidates_by_priority(candidates, &mut handled_candidates, candidate_is_control_priority);
        self.select_candidates_by_priority(candidates, &mut handled_candidates, candidate_is_register_only_priority);

        for (candidate_ordinal, candidate) in candidates.iter().copied().enumerate() {
            if handled_candidates[candidate_ordinal] {
                continue;
            }
            if candidate.is_memory_package() && !candidate.has_local_register_producer() {
                self.skipped_dependency_package_count = self.skipped_dependency_package_count.saturating_add(1);
            }
        }
    }

    fn select_candidates_by_priority(
        &mut self,
        candidates: &[RuntimeGbaEffectGraphPreparedPackageCandidate],
        handled_candidates: &mut [bool],
        priority: fn(RuntimeGbaEffectGraphPreparedPackageCandidate) -> bool,
    ) {
        for candidate_ordinal in sorted_unhandled_candidate_indices_by_priority(candidates, handled_candidates, priority) {
            let candidate = candidates[candidate_ordinal];
            handled_candidates[candidate_ordinal] = true;
            self.select_candidate_or_skip_for_budget(candidate);
        }
    }

    fn select_candidates_by_priority_with_selection_limit(
        &mut self,
        candidates: &[RuntimeGbaEffectGraphPreparedPackageCandidate],
        handled_candidates: &mut [bool],
        priority: fn(RuntimeGbaEffectGraphPreparedPackageCandidate) -> bool,
        selection_instruction_limit: u64,
    ) {
        for candidate_ordinal in sorted_unhandled_candidate_indices_by_priority(candidates, handled_candidates, priority) {
            let candidate = candidates[candidate_ordinal];
            handled_candidates[candidate_ordinal] = true;
            if self
                .selected_package_import_instruction_count
                .saturating_add(candidate.instruction_count)
                > selection_instruction_limit
            {
                continue;
            }
            self.select_candidate_or_skip_for_budget(candidate);
        }
    }

    fn select_candidate_or_skip_for_budget(
        &mut self,
        candidate: RuntimeGbaEffectGraphPreparedPackageCandidate,
    ) {
        if self
            .selected_package_import_instruction_count
            .saturating_add(candidate.instruction_count)
            > self.selection_instruction_budget
        {
            self.skipped_budget_package_count = self.skipped_budget_package_count.saturating_add(1);
            self.skipped_budget_import_instruction_count = self
                .skipped_budget_import_instruction_count
                .saturating_add(candidate.instruction_count);
            return;
        }

        self.selected_package_count = self.selected_package_count.saturating_add(1);
        self.selected_package_import_instruction_count = self
            .selected_package_import_instruction_count
            .saturating_add(candidate.instruction_count);
        if candidate.is_memory_package() {
            self.selected_memory_package_count = self.selected_memory_package_count.saturating_add(1);
            self.selected_memory_package_import_instruction_count = self
                .selected_memory_package_import_instruction_count
                .saturating_add(candidate.instruction_count);
        }
        if candidate.has_control_imports() {
            self.selected_control_package_count = self.selected_control_package_count.saturating_add(1);
        }
        if candidate.has_dynamic_exit() {
            self.selected_dynamic_exit_package_count = self.selected_dynamic_exit_package_count.saturating_add(1);
        }
    }
}

fn selected_package_fits_budget(
    candidate: RuntimeGbaEffectGraphPreparedPackageCandidate,
    selected_instruction_count: u64,
) -> bool {
    selected_instruction_count.saturating_add(candidate.instruction_count()) <= PREPARED_PACKAGE_SELECTION_INSTRUCTION_BUDGET
}

fn select_candidate_indices_by_priority(
    candidates: &[RuntimeGbaEffectGraphPreparedPackageCandidate],
    handled_candidates: &mut [bool],
    selected_indices: &mut Vec<usize>,
    selected_instruction_count: &mut u64,
    priority: fn(RuntimeGbaEffectGraphPreparedPackageCandidate) -> bool,
) {
    for candidate_ordinal in sorted_unhandled_candidate_indices_by_priority(candidates, handled_candidates, priority) {
        let candidate = candidates[candidate_ordinal];
        handled_candidates[candidate_ordinal] = true;
        if selected_package_fits_budget(candidate, *selected_instruction_count) {
            *selected_instruction_count = selected_instruction_count.saturating_add(candidate.instruction_count());
            selected_indices.push(candidate_ordinal);
        }
    }
}

fn select_candidate_indices_by_priority_with_selection_limit(
    candidates: &[RuntimeGbaEffectGraphPreparedPackageCandidate],
    handled_candidates: &mut [bool],
    selected_indices: &mut Vec<usize>,
    selected_instruction_count: &mut u64,
    priority: fn(RuntimeGbaEffectGraphPreparedPackageCandidate) -> bool,
    selection_instruction_limit: u64,
) {
    for candidate_ordinal in sorted_unhandled_candidate_indices_by_priority(candidates, handled_candidates, priority) {
        let candidate = candidates[candidate_ordinal];
        handled_candidates[candidate_ordinal] = true;
        if selected_instruction_count.saturating_add(candidate.instruction_count()) > selection_instruction_limit {
            continue;
        }
        if selected_package_fits_budget(candidate, *selected_instruction_count) {
            *selected_instruction_count = selected_instruction_count.saturating_add(candidate.instruction_count());
            selected_indices.push(candidate_ordinal);
        }
    }
}

fn sorted_unhandled_candidate_indices_by_priority(
    candidates: &[RuntimeGbaEffectGraphPreparedPackageCandidate],
    handled_candidates: &[bool],
    priority: fn(RuntimeGbaEffectGraphPreparedPackageCandidate) -> bool,
) -> Vec<usize> {
    let mut candidate_indices = candidates
        .iter()
        .copied()
        .enumerate()
        .filter_map(|(candidate_ordinal, candidate)| (!handled_candidates[candidate_ordinal] && priority(candidate)).then_some(candidate_ordinal))
        .collect::<Vec<_>>();
    candidate_indices.sort_unstable_by_key(|candidate_ordinal| (candidates[*candidate_ordinal].instruction_count(), *candidate_ordinal));
    candidate_indices
}

fn candidate_is_control_priority(candidate: RuntimeGbaEffectGraphPreparedPackageCandidate) -> bool {
    !candidate.is_memory_package() && candidate.has_control_imports()
}

fn candidate_is_dynamic_self_contained_memory_priority(candidate: RuntimeGbaEffectGraphPreparedPackageCandidate) -> bool {
    candidate.is_dynamic_self_contained_memory_package()
}

fn candidate_is_dependency_complete_backend_owned_memory_priority(candidate: RuntimeGbaEffectGraphPreparedPackageCandidate) -> bool {
    candidate.is_dependency_complete_backend_owned_memory_package()
}

fn candidate_is_dynamic_direct_memory_priority(candidate: RuntimeGbaEffectGraphPreparedPackageCandidate) -> bool {
    candidate.is_dynamic_direct_memory_package()
}

fn candidate_is_dependency_complete_direct_memory_priority(candidate: RuntimeGbaEffectGraphPreparedPackageCandidate) -> bool {
    candidate.is_dependency_complete_direct_memory_package()
}

fn candidate_is_dependency_complete_memory_priority(candidate: RuntimeGbaEffectGraphPreparedPackageCandidate) -> bool {
    candidate.is_dependency_complete_memory_package()
}

fn candidate_is_register_only_priority(candidate: RuntimeGbaEffectGraphPreparedPackageCandidate) -> bool {
    !candidate.is_memory_package() && !candidate.has_control_imports()
}

#[cfg(test)]
mod tests {
    use super::{
        PREPARED_PACKAGE_BACKEND_OWNED_MEMORY_SELECTION_INSTRUCTION_BUDGET, PREPARED_PACKAGE_SELECTION_INSTRUCTION_BUDGET,
        RuntimeGbaEffectGraphPreparedPackageCandidate, RuntimeGbaEffectGraphPreparedPackageStats,
    };

    #[test]
    fn prepared_package_selection_prioritizes_memory_packages_before_control_only_packages() {
        let candidates = [
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_parts(false, false, true, 4),
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_parts(true, true, false, 262_140),
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_self_contained_memory_parts(true, 1),
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_parts(true, false, false, 1),
        ];

        let selected_candidate_indices = RuntimeGbaEffectGraphPreparedPackageStats::selected_candidate_indices(&candidates);
        let package_stats = RuntimeGbaEffectGraphPreparedPackageStats::from_candidates(&candidates);

        assert_eq!(selected_candidate_indices.as_ref(), &[2, 0, 3]);
        assert_eq!(package_stats.selected_control_package_count(), 1);
        assert_eq!(package_stats.selected_memory_package_count(), 1);
        assert_eq!(package_stats.selected_dynamic_exit_package_count(), 2);
        assert_eq!(package_stats.selected_package_import_instruction_count(), 6);
        assert_eq!(package_stats.skipped_budget_package_count(), 0);
        assert_eq!(package_stats.skipped_budget_import_instruction_count(), 0);
    }

    #[test]
    fn prepared_package_selection_prioritizes_backend_owned_memory_before_direct_memory_packages() {
        let candidates = [
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_direct_memory_parts(true, 262_140),
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_parts(true, true, false, 4),
        ];

        let selected_candidate_indices = RuntimeGbaEffectGraphPreparedPackageStats::selected_candidate_indices(&candidates);
        let package_stats = RuntimeGbaEffectGraphPreparedPackageStats::from_candidates(&candidates);

        assert_eq!(selected_candidate_indices.as_ref(), &[1, 0]);
        assert_eq!(package_stats.selected_memory_package_count(), 2);
        assert_eq!(package_stats.selected_package_import_instruction_count(), 262_144);
    }

    #[test]
    fn prepared_package_selection_keeps_direct_memory_without_local_register_producer() {
        let candidates = [
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_dynamic_direct_memory_parts(false, 3),
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_parts(true, false, false, 1),
        ];

        let selected_candidate_indices = RuntimeGbaEffectGraphPreparedPackageStats::selected_candidate_indices(&candidates);
        let package_stats = RuntimeGbaEffectGraphPreparedPackageStats::from_candidates(&candidates);

        assert_eq!(selected_candidate_indices.as_ref(), &[0, 1]);
        assert_eq!(package_stats.selected_memory_package_count(), 1);
        assert_eq!(package_stats.skipped_dependency_package_count(), 0);
        assert_eq!(package_stats.selected_package_import_instruction_count(), 4);
    }

    #[test]
    fn prepared_package_selection_prioritizes_dynamic_direct_memory_before_static_direct_memory() {
        let candidates = [
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_direct_memory_parts(true, 1),
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_dynamic_direct_memory_parts(false, PREPARED_PACKAGE_SELECTION_INSTRUCTION_BUDGET),
        ];

        let selected_candidate_indices = RuntimeGbaEffectGraphPreparedPackageStats::selected_candidate_indices(&candidates);
        let package_stats = RuntimeGbaEffectGraphPreparedPackageStats::from_candidates(&candidates);

        assert_eq!(selected_candidate_indices.as_ref(), &[1]);
        assert_eq!(package_stats.selected_memory_package_count(), 1);
        assert_eq!(package_stats.selected_dynamic_exit_package_count(), 1);
        assert_eq!(
            package_stats.selected_package_import_instruction_count(),
            PREPARED_PACKAGE_SELECTION_INSTRUCTION_BUDGET
        );
        assert_eq!(package_stats.skipped_budget_package_count(), 1);
        assert_eq!(package_stats.skipped_budget_import_instruction_count(), 1);
    }

    #[test]
    fn prepared_package_selection_still_skips_static_direct_memory_without_local_register_producer() {
        let candidates = [
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_direct_memory_parts(false, 3),
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_parts(true, false, false, 1),
        ];

        let selected_candidate_indices = RuntimeGbaEffectGraphPreparedPackageStats::selected_candidate_indices(&candidates);
        let package_stats = RuntimeGbaEffectGraphPreparedPackageStats::from_candidates(&candidates);

        assert_eq!(selected_candidate_indices.as_ref(), &[1]);
        assert_eq!(package_stats.selected_memory_package_count(), 0);
        assert_eq!(package_stats.skipped_dependency_package_count(), 1);
        assert_eq!(package_stats.selected_package_import_instruction_count(), 1);
    }

    #[test]
    fn prepared_package_selection_caps_backend_owned_memory_before_direct_memory_packages() {
        let candidates = [
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_parts(
                true,
                true,
                false,
                PREPARED_PACKAGE_BACKEND_OWNED_MEMORY_SELECTION_INSTRUCTION_BUDGET,
            ),
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_parts(true, true, false, 1),
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_direct_memory_parts(
                true,
                PREPARED_PACKAGE_SELECTION_INSTRUCTION_BUDGET - PREPARED_PACKAGE_BACKEND_OWNED_MEMORY_SELECTION_INSTRUCTION_BUDGET,
            ),
        ];

        let selected_candidate_indices = RuntimeGbaEffectGraphPreparedPackageStats::selected_candidate_indices(&candidates);
        let package_stats = RuntimeGbaEffectGraphPreparedPackageStats::from_candidates(&candidates);

        assert_eq!(selected_candidate_indices.as_ref(), &[1, 2]);
        assert_eq!(package_stats.selected_memory_package_count(), 2);
        assert_eq!(
            package_stats.selected_package_import_instruction_count(),
            PREPARED_PACKAGE_SELECTION_INSTRUCTION_BUDGET - PREPARED_PACKAGE_BACKEND_OWNED_MEMORY_SELECTION_INSTRUCTION_BUDGET + 1
        );
        assert_eq!(package_stats.skipped_budget_package_count(), 0);
        assert_eq!(package_stats.skipped_budget_import_instruction_count(), 0);
    }

    #[test]
    fn prepared_package_selection_backend_owned_memory_cap_is_hard() {
        let candidates = [
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_parts(
                true,
                true,
                false,
                PREPARED_PACKAGE_BACKEND_OWNED_MEMORY_SELECTION_INSTRUCTION_BUDGET,
            ),
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_parts(true, true, false, 1),
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_parts(true, false, false, 1),
        ];

        let selected_candidate_indices = RuntimeGbaEffectGraphPreparedPackageStats::selected_candidate_indices(&candidates);
        let package_stats = RuntimeGbaEffectGraphPreparedPackageStats::from_candidates(&candidates);

        assert_eq!(selected_candidate_indices.as_ref(), &[1, 2]);
        assert_eq!(package_stats.selected_memory_package_count(), 1);
        assert_eq!(package_stats.selected_package_count(), 2);
        assert_eq!(package_stats.selected_package_import_instruction_count(), 2);
        assert_eq!(package_stats.skipped_budget_package_count(), 0);
    }

    #[test]
    fn prepared_package_selection_prefers_smaller_packages_within_priority() {
        let candidates = [
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_direct_memory_parts(true, 8),
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_direct_memory_parts(true, 2),
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_direct_memory_parts(true, 4),
        ];

        let selected_candidate_indices = RuntimeGbaEffectGraphPreparedPackageStats::selected_candidate_indices(&candidates);

        assert_eq!(selected_candidate_indices.as_ref(), &[1, 2, 0]);
    }
}
