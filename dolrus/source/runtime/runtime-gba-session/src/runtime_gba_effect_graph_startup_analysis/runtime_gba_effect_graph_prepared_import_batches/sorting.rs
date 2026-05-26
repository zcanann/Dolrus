use common_types::ScratchVec;
use emulation_arm_core::ArmExecutionMode;
use emulation_common_effect_graph_representations::{EffectGraphPreparedControlEntryKind, EffectGraphPreparedMemoryEntryKind};
use emulation_gba_machine::{
    GbaMachineArm7tdmiPreparedBlockMemoryEntryImport, GbaMachineArm7tdmiPreparedControlEntryImport, GbaMachineArm7tdmiPreparedRegisterEntryImport,
};
use rayon::prelude::*;

const PARALLEL_STATIC_PREPARED_IMPORT_SORT_MIN_COUNT: usize = 4096;

pub(super) fn merge_static_prepared_register_entry_imports_in_scratch(scratch: &mut ScratchVec<GbaMachineArm7tdmiPreparedRegisterEntryImport>) {
    let imports = scratch.as_mut_slice();
    if imports.len() >= PARALLEL_STATIC_PREPARED_IMPORT_SORT_MIN_COUNT {
        imports.par_sort_by_key(|entry_import| prepared_register_entry_import_merge_key(*entry_import));
    } else {
        imports.sort_by_key(|entry_import| prepared_register_entry_import_merge_key(*entry_import));
    }
    scratch.dedup_by(|left, right| left.instruction_address() == right.instruction_address() && left.execution_mode() == right.execution_mode());
}

pub(super) fn merge_static_prepared_block_memory_entry_imports_in_scratch(scratch: &mut ScratchVec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport>) {
    let imports = scratch.as_mut_slice();
    if imports.len() >= PARALLEL_STATIC_PREPARED_IMPORT_SORT_MIN_COUNT {
        imports.par_sort_by_key(|entry_import| prepared_block_memory_entry_import_merge_key(*entry_import));
    } else {
        imports.sort_by_key(|entry_import| prepared_block_memory_entry_import_merge_key(*entry_import));
    }
    scratch.dedup_by(|left, right| {
        left.instruction_address() == right.instruction_address() && left.execution_mode() == right.execution_mode() && left.kind() == right.kind()
    });
}

pub(super) fn merge_static_prepared_control_entry_imports_in_scratch(scratch: &mut ScratchVec<GbaMachineArm7tdmiPreparedControlEntryImport>) {
    let imports = scratch.as_mut_slice();
    if imports.len() >= PARALLEL_STATIC_PREPARED_IMPORT_SORT_MIN_COUNT {
        imports.par_sort_by_key(|entry_import| prepared_control_entry_import_merge_key(*entry_import));
    } else {
        imports.sort_by_key(|entry_import| prepared_control_entry_import_merge_key(*entry_import));
    }
    scratch.dedup_by(|left, right| {
        left.instruction_address() == right.instruction_address() && left.execution_mode() == right.execution_mode() && left.kind() == right.kind()
    });
}

fn prepared_register_entry_import_merge_key(entry_import: GbaMachineArm7tdmiPreparedRegisterEntryImport) -> (u32, u8, u16) {
    (
        entry_import.instruction_address(),
        execution_mode_rank(entry_import.execution_mode()),
        u16::MAX.saturating_sub(entry_import.op_count()),
    )
}

fn prepared_block_memory_entry_import_merge_key(entry_import: GbaMachineArm7tdmiPreparedBlockMemoryEntryImport) -> (u32, u8, u8, u8, u16, u64) {
    (
        entry_import.instruction_address(),
        execution_mode_rank(entry_import.execution_mode()),
        prepared_memory_entry_kind_rank(entry_import.kind()),
        prepared_direct_memory_dynamic_exit_rank(entry_import),
        u16::MAX.saturating_sub(entry_import.op_count()),
        u64::MAX.saturating_sub(entry_import.memory_effect_layout().transfer_byte_count()),
    )
}

fn prepared_direct_memory_dynamic_exit_rank(entry_import: GbaMachineArm7tdmiPreparedBlockMemoryEntryImport) -> u8 {
    if entry_import.kind() == EffectGraphPreparedMemoryEntryKind::DirectMemory && entry_import.exit_contract().has_dynamic_exit() {
        0
    } else {
        1
    }
}

fn prepared_control_entry_import_merge_key(entry_import: GbaMachineArm7tdmiPreparedControlEntryImport) -> (u32, u8, u8, u16) {
    (
        entry_import.instruction_address(),
        execution_mode_rank(entry_import.execution_mode()),
        prepared_control_entry_kind_rank(entry_import.kind()),
        u16::MAX.saturating_sub(entry_import.instruction_count()),
    )
}

pub(super) const fn execution_mode_rank(execution_mode: ArmExecutionMode) -> u8 {
    match execution_mode {
        ArmExecutionMode::Arm => 0,
        ArmExecutionMode::Thumb => 1,
    }
}

pub(super) const fn prepared_memory_entry_kind_rank(kind: EffectGraphPreparedMemoryEntryKind) -> u8 {
    match kind {
        EffectGraphPreparedMemoryEntryKind::DirectMemory => 0,
        EffectGraphPreparedMemoryEntryKind::DenseMemory => 1,
        EffectGraphPreparedMemoryEntryKind::BlockMemory => 2,
        EffectGraphPreparedMemoryEntryKind::None => 3,
    }
}

pub(super) const fn prepared_control_entry_kind_rank(kind: EffectGraphPreparedControlEntryKind) -> u8 {
    match kind {
        EffectGraphPreparedControlEntryKind::TerminalBranch => 0,
        EffectGraphPreparedControlEntryKind::None => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::{merge_static_prepared_block_memory_entry_imports_in_scratch, prepared_block_memory_entry_import_merge_key};
    use common_types::ScratchVec;
    use emulation_arm_core::ArmExecutionMode;
    use emulation_common_effect_graph_representations::{EffectGraphMemoryEffectLayout, EffectGraphPreparedExitContract};
    use emulation_gba_machine::{GbaMachineArm7tdmiPreparedBlockMemoryEntryImport, GbaMachineArm7tdmiPreparedMemoryEntryKind};

    #[test]
    fn direct_memory_dynamic_exit_imports_beat_longer_static_fallthrough_imports() {
        let instruction_address = 0x087F_F254;
        let static_import = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            instruction_address,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            3,
            EffectGraphMemoryEffectLayout::direct_read(3, 0, 2, 0),
        );
        let dynamic_import = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            instruction_address,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::direct_read(3, 0, 2, 0),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(instruction_address + 4),
                0xD1FC,
                u64::from(instruction_address + 10),
                u64::from(instruction_address + 4),
            ),
        );

        assert!(prepared_block_memory_entry_import_merge_key(dynamic_import) < prepared_block_memory_entry_import_merge_key(static_import));

        let mut scratch = ScratchVec::default();
        scratch.extend_from_slice(&[static_import, dynamic_import]);

        merge_static_prepared_block_memory_entry_imports_in_scratch(&mut scratch);

        assert_eq!(scratch.as_slice(), &[dynamic_import]);
    }
}
