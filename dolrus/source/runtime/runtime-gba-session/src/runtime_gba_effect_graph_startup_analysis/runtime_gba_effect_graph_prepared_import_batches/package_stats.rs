use emulation_gba_machine::{
    GbaMachineArm7tdmiPreparedBlockMemoryEntryImport, GbaMachineArm7tdmiPreparedControlEntryImport, GbaMachineArm7tdmiPreparedRegisterEntryImport,
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RuntimeGbaEffectGraphPreparedPackageStats {
    package_count: usize,
    register_only_package_count: usize,
    memory_package_count: usize,
    memory_package_with_local_register_producer_count: usize,
    memory_package_without_local_register_producer_count: usize,
    control_only_package_count: usize,
    import_instruction_count: u64,
    memory_package_import_instruction_count: u64,
    max_package_import_instruction_count: u64,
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

    pub const fn import_instruction_count(self) -> u64 {
        self.import_instruction_count
    }

    pub const fn memory_package_import_instruction_count(self) -> u64 {
        self.memory_package_import_instruction_count
    }

    pub const fn max_package_import_instruction_count(self) -> u64 {
        self.max_package_import_instruction_count
    }

    pub(super) fn record_package(
        &mut self,
        static_prepared_register_entry_imports: &[GbaMachineArm7tdmiPreparedRegisterEntryImport],
        static_prepared_block_memory_entry_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
        static_prepared_control_entry_imports: &[GbaMachineArm7tdmiPreparedControlEntryImport],
    ) {
        let has_register_imports = !static_prepared_register_entry_imports.is_empty();
        let has_block_memory_imports = !static_prepared_block_memory_entry_imports.is_empty();
        let has_control_imports = !static_prepared_control_entry_imports.is_empty();
        if !has_register_imports && !has_block_memory_imports && !has_control_imports {
            return;
        }

        let package_instruction_count = static_prepared_register_entry_imports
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

        self.package_count = self.package_count.saturating_add(1);
        self.import_instruction_count = self
            .import_instruction_count
            .saturating_add(package_instruction_count);
        self.max_package_import_instruction_count = self
            .max_package_import_instruction_count
            .max(package_instruction_count);

        if has_block_memory_imports {
            self.memory_package_count = self.memory_package_count.saturating_add(1);
            self.memory_package_import_instruction_count = self
                .memory_package_import_instruction_count
                .saturating_add(package_instruction_count);
            if has_register_imports {
                self.memory_package_with_local_register_producer_count = self
                    .memory_package_with_local_register_producer_count
                    .saturating_add(1);
            } else {
                self.memory_package_without_local_register_producer_count = self
                    .memory_package_without_local_register_producer_count
                    .saturating_add(1);
            }
        } else if has_register_imports && !has_control_imports {
            self.register_only_package_count = self.register_only_package_count.saturating_add(1);
        } else if has_control_imports && !has_register_imports {
            self.control_only_package_count = self.control_only_package_count.saturating_add(1);
        }
    }

    pub(super) fn add(
        &mut self,
        stats: Self,
    ) {
        self.package_count = self.package_count.saturating_add(stats.package_count);
        self.register_only_package_count = self
            .register_only_package_count
            .saturating_add(stats.register_only_package_count);
        self.memory_package_count = self
            .memory_package_count
            .saturating_add(stats.memory_package_count);
        self.memory_package_with_local_register_producer_count = self
            .memory_package_with_local_register_producer_count
            .saturating_add(stats.memory_package_with_local_register_producer_count);
        self.memory_package_without_local_register_producer_count = self
            .memory_package_without_local_register_producer_count
            .saturating_add(stats.memory_package_without_local_register_producer_count);
        self.control_only_package_count = self
            .control_only_package_count
            .saturating_add(stats.control_only_package_count);
        self.import_instruction_count = self
            .import_instruction_count
            .saturating_add(stats.import_instruction_count);
        self.memory_package_import_instruction_count = self
            .memory_package_import_instruction_count
            .saturating_add(stats.memory_package_import_instruction_count);
        self.max_package_import_instruction_count = self
            .max_package_import_instruction_count
            .max(stats.max_package_import_instruction_count);
    }
}
