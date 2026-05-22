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

fn prepared_block_memory_entry_import_merge_key(entry_import: GbaMachineArm7tdmiPreparedBlockMemoryEntryImport) -> (u32, u8, u8, u16, u64) {
    (
        entry_import.instruction_address(),
        execution_mode_rank(entry_import.execution_mode()),
        prepared_memory_entry_kind_rank(entry_import.kind()),
        u16::MAX.saturating_sub(entry_import.op_count()),
        u64::MAX.saturating_sub(entry_import.memory_effect_layout().transfer_byte_count()),
    )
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
