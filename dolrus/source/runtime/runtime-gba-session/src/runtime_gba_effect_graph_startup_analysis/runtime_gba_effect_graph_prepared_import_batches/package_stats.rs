use emulation_gba_machine::{
    GbaMachineArm7tdmiPreparedBlockMemoryEntryImport, GbaMachineArm7tdmiPreparedControlEntryImport, GbaMachineArm7tdmiPreparedMemoryEntryKind,
    GbaMachineArm7tdmiPreparedRegisterEntryImport,
};

const PREPARED_PACKAGE_SELECTION_INSTRUCTION_BUDGET: u64 = 256 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct RuntimeGbaEffectGraphPreparedPackageCandidate {
    has_register_imports: bool,
    has_block_memory_imports: bool,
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
            has_self_contained_block_memory_imports: false,
            has_control_imports,
            has_dynamic_exit: has_control_imports,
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

    pub(super) const fn is_dependency_complete_memory_package(self) -> bool {
        self.has_block_memory_imports && (self.has_register_imports || self.has_self_contained_block_memory_imports)
    }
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
        for (candidate_index, candidate) in candidates.iter().copied().enumerate() {
            if candidate.is_memory_package() || !candidate.has_control_imports() {
                continue;
            }
            if selected_package_fits_budget(candidate, selected_instruction_count) {
                selected_instruction_count = selected_instruction_count.saturating_add(candidate.instruction_count());
                selected_indices.push(candidate_index);
            }
        }

        for (candidate_index, candidate) in candidates.iter().copied().enumerate() {
            if !candidate.is_dependency_complete_memory_package() {
                continue;
            }
            if selected_package_fits_budget(candidate, selected_instruction_count) {
                selected_instruction_count = selected_instruction_count.saturating_add(candidate.instruction_count());
                selected_indices.push(candidate_index);
            }
        }

        for (candidate_index, candidate) in candidates.iter().copied().enumerate() {
            if candidate.is_memory_package() || candidate.has_control_imports() {
                continue;
            }
            if selected_package_fits_budget(candidate, selected_instruction_count) {
                selected_instruction_count = selected_instruction_count.saturating_add(candidate.instruction_count());
                selected_indices.push(candidate_index);
            }
        }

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
        for candidate in candidates {
            if candidate.is_memory_package() || !candidate.has_control_imports() {
                continue;
            }
            self.select_candidate_or_skip_for_budget(*candidate);
        }

        for candidate in candidates {
            if !candidate.is_dependency_complete_memory_package() {
                if candidate.is_memory_package() && !candidate.has_local_register_producer() {
                    self.skipped_dependency_package_count = self.skipped_dependency_package_count.saturating_add(1);
                }
                continue;
            }
            self.select_candidate_or_skip_for_budget(*candidate);
        }

        for candidate in candidates {
            if candidate.is_memory_package() || candidate.has_control_imports() {
                continue;
            }
            self.select_candidate_or_skip_for_budget(*candidate);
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
