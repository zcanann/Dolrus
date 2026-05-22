use anyhow::{Context, Result, bail};
use emulation_arm_core::ArmExecutionMode;
use emulation_common_effect_graph_representations::{
    EffectGraphAuditSummary, EffectGraphBulkMemoryPlanKind, EffectGraphBulkMemoryPlans, EffectGraphDenseMemoryExecutorContracts,
    EffectGraphDenseMemoryExecutorKind, EffectGraphExecutableEffectBlockHandle, EffectGraphExecutableSpanLoweringClass, EffectGraphMemoryEffectPattern,
    EffectGraphPreparedSummaryBundle, EffectGraphSummaryBundle,
};
use emulation_gba_machine::{GbaMachineArm7tdmiPreparedBlockMemoryEntryImport, GbaMachineArm7tdmiPreparedRegisterEntryImport};
use runtime_gba_session::{
    RuntimeGbaEffectGraphBuildRangeStats, RuntimeGbaEffectGraphBundleStats, build_runtime_gba_effect_graph_startup_analysis_with_seed_addresses,
};
use serde::Serialize;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug)]
struct GbaEffectGraphAuditOptions {
    arm_seed_block_start_addresses: Vec<u64>,
    json_output_path: Option<PathBuf>,
    max_byte_count: Option<usize>,
    rom_path: PathBuf,
    thumb_seed_block_start_addresses: Vec<u64>,
}

#[derive(Clone, Debug, Serialize)]
struct GbaEffectGraphAuditReport {
    rom_path: String,
    rom_byte_count: usize,
    audited_byte_count: usize,
    arm_seed_block_start_address_count: usize,
    thumb_seed_block_start_address_count: usize,
    build_ranges: SerializableRuntimeGbaEffectGraphBuildRangeStats,
    note: &'static str,
    seed_containing_summaries: Vec<SerializableSeedContainingSummary>,
    seed_prepared_register_imports: Vec<SerializablePreparedRegisterImport>,
    seed_prepared_block_memory_imports: Vec<SerializablePreparedBlockMemoryImport>,
    arm_linear: SerializableEffectGraphAuditSummary,
    arm_linear_bundle: SerializableEffectGraphBundleSummary,
    thumb_linear: SerializableEffectGraphAuditSummary,
    thumb_linear_bundle: SerializableEffectGraphBundleSummary,
}

#[derive(Clone, Debug, Serialize)]
struct SerializableRuntimeGbaEffectGraphBuildRangeStats {
    arm_range_count: usize,
    thumb_range_count: usize,
    arm_seeded_range_count: usize,
    thumb_seeded_range_count: usize,
    bytes_per_range: usize,
}

#[derive(Clone, Debug, Serialize)]
struct SerializableEffectGraphAuditSummary {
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

#[derive(Clone, Debug, Serialize)]
struct SerializableEffectGraphBundleSummary {
    generation: u64,
    summary_count: usize,
    dependency_count: usize,
    lookup_record_count: usize,
    executable_span_count: usize,
    executable_effect_block_count: usize,
    dense_executable_effect_block_count: usize,
    mixed_executable_effect_block_count: usize,
    dense_memory_executor_contract_count: usize,
    bulk_memory_plan_count: usize,
    executable_span_lowering_classes: Vec<SerializableEffectGraphExecutableSpanLoweringClassSummary>,
    executable_span_memory_effect_patterns: Vec<SerializableEffectGraphExecutableSpanMemoryEffectPatternSummary>,
    executable_effect_block_memory_effect_patterns: Vec<SerializableEffectGraphExecutableSpanMemoryEffectPatternSummary>,
    dense_memory_executor_contract_kinds: Vec<SerializableEffectGraphDenseMemoryExecutorContractKindSummary>,
    bulk_memory_plan_kinds: Vec<SerializableEffectGraphBulkMemoryPlanKindSummary>,
    first_summary_usable: bool,
}

#[derive(Clone, Debug, Serialize)]
struct SerializableEffectGraphExecutableSpanLoweringClassSummary {
    label: &'static str,
    span_count: usize,
    instruction_count: u64,
}

#[derive(Clone, Debug, Serialize)]
struct SerializableEffectGraphExecutableSpanMemoryEffectPatternSummary {
    label: &'static str,
    span_count: usize,
    instruction_count: u64,
}

#[derive(Clone, Debug, Serialize)]
struct SerializableEffectGraphDenseMemoryExecutorContractKindSummary {
    label: &'static str,
    contract_count: usize,
    instruction_count: u64,
}

#[derive(Clone, Debug, Serialize)]
struct SerializableEffectGraphBulkMemoryPlanKindSummary {
    label: &'static str,
    plan_count: usize,
    byte_count: u64,
}

#[derive(Clone, Debug, Serialize)]
struct SerializableSeedContainingSummary {
    requested_address: String,
    execution_mode: &'static str,
    entry_address: String,
    end_address_exclusive: String,
    instruction_count: u32,
    memory_effect_instruction_count: u32,
    memory_effect_pattern: String,
    first_memory_effect_address: Option<String>,
    straight_line_optimizable: bool,
}

#[derive(Clone, Debug, Serialize)]
struct SerializablePreparedRegisterImport {
    address: String,
    execution_mode: &'static str,
    op_count: u16,
}

#[derive(Clone, Debug, Serialize)]
struct SerializablePreparedBlockMemoryImport {
    address: String,
    execution_mode: &'static str,
    kind: String,
    op_count: u16,
    access_byte_width: u8,
    transfer_count: u32,
    transfer_byte_count: u64,
    data_register_mask: String,
    ordered_data_register_slots: String,
    source_base_register_index: Option<u8>,
    destination_base_register_index: Option<u8>,
    block_transfer_increments_address: bool,
    block_transfer_pre_indexes: bool,
    block_transfer_writes_back: bool,
}

impl SerializableEffectGraphBundleSummary {
    fn from_bundle_and_stats(
        prepared_bundle: &EffectGraphPreparedSummaryBundle,
        stats: RuntimeGbaEffectGraphBundleStats,
    ) -> Self {
        let bundle = prepared_bundle.summary_bundle();
        let dense_memory_executor_contracts = prepared_bundle.dense_memory_executor_contracts();
        let bulk_memory_plans = prepared_bundle.bulk_memory_plans();
        Self {
            generation: stats.generation(),
            summary_count: stats.summary_count(),
            dependency_count: stats.dependency_count(),
            lookup_record_count: stats.lookup_record_count(),
            executable_span_count: stats.executable_span_count(),
            executable_effect_block_count: stats.executable_effect_block_count(),
            dense_executable_effect_block_count: dense_executable_effect_block_count(bundle),
            mixed_executable_effect_block_count: mixed_executable_effect_block_count(bundle),
            dense_memory_executor_contract_count: stats.dense_memory_executor_contract_count(),
            bulk_memory_plan_count: stats.bulk_memory_plan_count(),
            executable_span_lowering_classes: executable_span_lowering_class_summaries(bundle),
            executable_span_memory_effect_patterns: executable_span_memory_effect_pattern_summaries(bundle),
            executable_effect_block_memory_effect_patterns: executable_effect_block_memory_effect_pattern_summaries(bundle),
            dense_memory_executor_contract_kinds: dense_memory_executor_contract_kind_summaries(bundle, dense_memory_executor_contracts),
            bulk_memory_plan_kinds: bulk_memory_plan_kind_summaries(bundle, bulk_memory_plans),
            first_summary_usable: stats.first_summary_usable(),
        }
    }
}

impl SerializableSeedContainingSummary {
    fn from_summary_hit(
        requested_address: u64,
        summary_hit: runtime_gba_session::RuntimeGbaEffectGraphSummaryHit,
    ) -> Self {
        let summary = summary_hit.summary_record();
        Self {
            requested_address: format!("0x{requested_address:08X}"),
            execution_mode: gba_instruction_set_label(summary.instruction_set()),
            entry_address: format!("0x{:08X}", summary.entry_address()),
            end_address_exclusive: format!("0x{:08X}", summary.end_address_exclusive()),
            instruction_count: summary.instruction_count(),
            memory_effect_instruction_count: summary.memory_effect_instruction_count(),
            memory_effect_pattern: format!("{:?}", summary.memory_effect_pattern()),
            first_memory_effect_address: summary
                .first_memory_effect_address()
                .map(|address| format!("0x{address:08X}")),
            straight_line_optimizable: summary.is_straight_line_optimizable_candidate(),
        }
    }
}

impl SerializablePreparedRegisterImport {
    fn from_import(entry_import: GbaMachineArm7tdmiPreparedRegisterEntryImport) -> Self {
        Self {
            address: format!("0x{:08X}", entry_import.instruction_address()),
            execution_mode: execution_mode_label(entry_import.execution_mode()),
            op_count: entry_import.op_count(),
        }
    }
}

impl SerializablePreparedBlockMemoryImport {
    fn from_import(entry_import: GbaMachineArm7tdmiPreparedBlockMemoryEntryImport) -> Self {
        let layout = entry_import.memory_effect_layout();
        Self {
            address: format!("0x{:08X}", entry_import.instruction_address()),
            execution_mode: execution_mode_label(entry_import.execution_mode()),
            kind: format!("{:?}", entry_import.kind()),
            op_count: entry_import.op_count(),
            access_byte_width: layout.access_byte_width(),
            transfer_count: layout.transfer_count(),
            transfer_byte_count: layout.transfer_byte_count(),
            data_register_mask: format!("0x{:04X}", layout.data_register_mask()),
            ordered_data_register_slots: format!("0x{:016X}", layout.ordered_data_register_slots()),
            source_base_register_index: layout.source_base_register_index(),
            destination_base_register_index: layout.destination_base_register_index(),
            block_transfer_increments_address: layout.block_transfer_increments_address(),
            block_transfer_pre_indexes: layout.block_transfer_pre_indexes(),
            block_transfer_writes_back: layout.block_transfer_writes_back(),
        }
    }
}

fn execution_mode_label(execution_mode: ArmExecutionMode) -> &'static str {
    match execution_mode {
        ArmExecutionMode::Arm => "arm",
        ArmExecutionMode::Thumb => "thumb",
    }
}

fn gba_instruction_set_label(instruction_set: emulation_common_effect_graph_representations::EffectInstructionSet) -> &'static str {
    match instruction_set {
        emulation_common_effect_graph_representations::EffectInstructionSet::ARM7TDMI_ARM => "arm",
        emulation_common_effect_graph_representations::EffectInstructionSet::ARM7TDMI_THUMB => "thumb",
        _ => "other",
    }
}

fn seed_containing_summaries(
    startup_analysis: &runtime_gba_session::RuntimeGbaEffectGraphStartupAnalysis,
    arm_seed_addresses: &[u64],
    thumb_seed_addresses: &[u64],
) -> Vec<SerializableSeedContainingSummary> {
    arm_seed_addresses
        .iter()
        .filter_map(|seed_address| {
            startup_analysis
                .summary_containing_address(*seed_address, emulation_common_effect_graph_representations::EffectInstructionSet::ARM7TDMI_ARM)
                .map(|summary_hit| SerializableSeedContainingSummary::from_summary_hit(*seed_address, summary_hit))
        })
        .chain(thumb_seed_addresses.iter().filter_map(|seed_address| {
            startup_analysis
                .summary_containing_address(
                    *seed_address,
                    emulation_common_effect_graph_representations::EffectInstructionSet::ARM7TDMI_THUMB,
                )
                .map(|summary_hit| SerializableSeedContainingSummary::from_summary_hit(*seed_address, summary_hit))
        }))
        .collect()
}

fn seed_prepared_register_imports(
    startup_analysis: &runtime_gba_session::RuntimeGbaEffectGraphStartupAnalysis,
    arm_seed_addresses: &[u64],
    thumb_seed_addresses: &[u64],
) -> Vec<SerializablePreparedRegisterImport> {
    startup_analysis
        .static_prepared_register_entry_imports()
        .iter()
        .copied()
        .filter(|entry_import| match entry_import.execution_mode() {
            ArmExecutionMode::Arm => arm_seed_addresses
                .iter()
                .any(|seed_address| u32::try_from(*seed_address) == Ok(entry_import.instruction_address())),
            ArmExecutionMode::Thumb => thumb_seed_addresses
                .iter()
                .any(|seed_address| u32::try_from(*seed_address) == Ok(entry_import.instruction_address())),
        })
        .map(SerializablePreparedRegisterImport::from_import)
        .collect()
}

fn seed_prepared_block_memory_imports(
    startup_analysis: &runtime_gba_session::RuntimeGbaEffectGraphStartupAnalysis,
    arm_seed_addresses: &[u64],
    thumb_seed_addresses: &[u64],
) -> Vec<SerializablePreparedBlockMemoryImport> {
    startup_analysis
        .static_prepared_block_memory_entry_imports()
        .iter()
        .copied()
        .filter(|entry_import| match entry_import.execution_mode() {
            ArmExecutionMode::Arm => arm_seed_addresses
                .iter()
                .any(|seed_address| u32::try_from(*seed_address) == Ok(entry_import.instruction_address())),
            ArmExecutionMode::Thumb => thumb_seed_addresses
                .iter()
                .any(|seed_address| u32::try_from(*seed_address) == Ok(entry_import.instruction_address())),
        })
        .map(SerializablePreparedBlockMemoryImport::from_import)
        .collect()
}

fn dense_executable_effect_block_count(bundle: &EffectGraphSummaryBundle) -> usize {
    bundle
        .executable_effect_blocks()
        .iter()
        .filter(|effect_block| effect_block.memory_payload_is_dense())
        .count()
}

fn mixed_executable_effect_block_count(bundle: &EffectGraphSummaryBundle) -> usize {
    bundle
        .executable_effect_blocks()
        .len()
        .saturating_sub(dense_executable_effect_block_count(bundle))
}

fn executable_effect_block_memory_effect_pattern_summaries(
    bundle: &EffectGraphSummaryBundle
) -> Vec<SerializableEffectGraphExecutableSpanMemoryEffectPatternSummary> {
    let mut fill_candidate = SerializableEffectGraphExecutableSpanMemoryEffectPatternSummary {
        label: "fill_candidate",
        span_count: 0,
        instruction_count: 0,
    };
    let mut table_init_candidate = SerializableEffectGraphExecutableSpanMemoryEffectPatternSummary {
        label: "table_init_candidate",
        span_count: 0,
        instruction_count: 0,
    };
    let mut copy_candidate = SerializableEffectGraphExecutableSpanMemoryEffectPatternSummary {
        label: "copy_candidate",
        span_count: 0,
        instruction_count: 0,
    };
    let mut block_memory_candidate = SerializableEffectGraphExecutableSpanMemoryEffectPatternSummary {
        label: "block_memory_candidate",
        span_count: 0,
        instruction_count: 0,
    };

    for effect_block in bundle.executable_effect_blocks() {
        let summary = match effect_block.memory_effect_pattern() {
            EffectGraphMemoryEffectPattern::FillCandidate => &mut fill_candidate,
            EffectGraphMemoryEffectPattern::TableInitCandidate => &mut table_init_candidate,
            EffectGraphMemoryEffectPattern::CopyCandidate => &mut copy_candidate,
            EffectGraphMemoryEffectPattern::BlockMemoryCandidate => &mut block_memory_candidate,
            EffectGraphMemoryEffectPattern::GenericMemoryEffect | EffectGraphMemoryEffectPattern::None => continue,
        };
        summary.span_count = summary.span_count.saturating_add(1);
        summary.instruction_count = summary
            .instruction_count
            .saturating_add(u64::from(effect_block.instruction_count()));
    }

    vec![
        fill_candidate,
        table_init_candidate,
        copy_candidate,
        block_memory_candidate,
    ]
}

fn dense_memory_executor_contract_kind_summaries(
    bundle: &EffectGraphSummaryBundle,
    contracts: &EffectGraphDenseMemoryExecutorContracts,
) -> Vec<SerializableEffectGraphDenseMemoryExecutorContractKindSummary> {
    let mut fill = SerializableEffectGraphDenseMemoryExecutorContractKindSummary {
        label: "fill",
        contract_count: 0,
        instruction_count: 0,
    };
    let mut table_init = SerializableEffectGraphDenseMemoryExecutorContractKindSummary {
        label: "table_init",
        contract_count: 0,
        instruction_count: 0,
    };
    let mut copy = SerializableEffectGraphDenseMemoryExecutorContractKindSummary {
        label: "copy",
        contract_count: 0,
        instruction_count: 0,
    };
    let mut block_memory = SerializableEffectGraphDenseMemoryExecutorContractKindSummary {
        label: "block_memory",
        contract_count: 0,
        instruction_count: 0,
    };

    for (effect_block_index, _effect_block) in bundle.executable_effect_blocks().iter().enumerate() {
        let Some(effect_block_index) = u32::try_from(effect_block_index).ok() else {
            continue;
        };
        let effect_block_handle = EffectGraphExecutableEffectBlockHandle::new(effect_block_index);
        let contract = *contracts.contract(contracts.contract_handle_for_effect_block(effect_block_handle));
        let summary = match contract.kind() {
            EffectGraphDenseMemoryExecutorKind::Fill => &mut fill,
            EffectGraphDenseMemoryExecutorKind::TableInit => &mut table_init,
            EffectGraphDenseMemoryExecutorKind::Copy => &mut copy,
            EffectGraphDenseMemoryExecutorKind::BlockMemory => &mut block_memory,
            EffectGraphDenseMemoryExecutorKind::Noop => continue,
        };
        summary.contract_count = summary.contract_count.saturating_add(1);
        summary.instruction_count = summary
            .instruction_count
            .saturating_add(u64::from(contract.instruction_count()));
    }

    vec![fill, table_init, copy, block_memory]
}

fn bulk_memory_plan_kind_summaries(
    bundle: &EffectGraphSummaryBundle,
    plans: &EffectGraphBulkMemoryPlans,
) -> Vec<SerializableEffectGraphBulkMemoryPlanKindSummary> {
    let mut fill = SerializableEffectGraphBulkMemoryPlanKindSummary {
        label: "fill",
        plan_count: 0,
        byte_count: 0,
    };
    let mut copy = SerializableEffectGraphBulkMemoryPlanKindSummary {
        label: "copy",
        plan_count: 0,
        byte_count: 0,
    };

    for (effect_block_index, _effect_block) in bundle.executable_effect_blocks().iter().enumerate() {
        let Some(effect_block_index) = u32::try_from(effect_block_index).ok() else {
            continue;
        };
        let plan = *plans.plan(plans.plan_handle_for_effect_block(EffectGraphExecutableEffectBlockHandle::new(effect_block_index)));
        let summary = match plan.kind() {
            EffectGraphBulkMemoryPlanKind::Fill => &mut fill,
            EffectGraphBulkMemoryPlanKind::Copy => &mut copy,
            EffectGraphBulkMemoryPlanKind::Noop => continue,
        };
        summary.plan_count = summary.plan_count.saturating_add(1);
        summary.byte_count = summary.byte_count.saturating_add(plan.transfer_byte_count());
    }

    vec![fill, copy]
}

fn executable_span_memory_effect_pattern_summaries(bundle: &EffectGraphSummaryBundle) -> Vec<SerializableEffectGraphExecutableSpanMemoryEffectPatternSummary> {
    let mut fill_candidate = SerializableEffectGraphExecutableSpanMemoryEffectPatternSummary {
        label: "fill_candidate",
        span_count: 0,
        instruction_count: 0,
    };
    let mut table_init_candidate = SerializableEffectGraphExecutableSpanMemoryEffectPatternSummary {
        label: "table_init_candidate",
        span_count: 0,
        instruction_count: 0,
    };
    let mut copy_candidate = SerializableEffectGraphExecutableSpanMemoryEffectPatternSummary {
        label: "copy_candidate",
        span_count: 0,
        instruction_count: 0,
    };
    let mut block_memory_candidate = SerializableEffectGraphExecutableSpanMemoryEffectPatternSummary {
        label: "block_memory_candidate",
        span_count: 0,
        instruction_count: 0,
    };
    let mut generic_memory_effect = SerializableEffectGraphExecutableSpanMemoryEffectPatternSummary {
        label: "generic_memory_effect",
        span_count: 0,
        instruction_count: 0,
    };
    let mut none = SerializableEffectGraphExecutableSpanMemoryEffectPatternSummary {
        label: "none",
        span_count: 0,
        instruction_count: 0,
    };

    for span in bundle.executable_spans() {
        let summary = match span.memory_effect_pattern() {
            EffectGraphMemoryEffectPattern::FillCandidate => &mut fill_candidate,
            EffectGraphMemoryEffectPattern::TableInitCandidate => &mut table_init_candidate,
            EffectGraphMemoryEffectPattern::CopyCandidate => &mut copy_candidate,
            EffectGraphMemoryEffectPattern::BlockMemoryCandidate => &mut block_memory_candidate,
            EffectGraphMemoryEffectPattern::GenericMemoryEffect => &mut generic_memory_effect,
            EffectGraphMemoryEffectPattern::None => &mut none,
        };
        summary.span_count = summary.span_count.saturating_add(1);
        summary.instruction_count = summary
            .instruction_count
            .saturating_add(u64::from(span.instruction_count()));
    }

    vec![
        fill_candidate,
        table_init_candidate,
        copy_candidate,
        block_memory_candidate,
        generic_memory_effect,
        none,
    ]
}

fn executable_span_lowering_class_summaries(bundle: &EffectGraphSummaryBundle) -> Vec<SerializableEffectGraphExecutableSpanLoweringClassSummary> {
    let mut straight_line_register_only = SerializableEffectGraphExecutableSpanLoweringClassSummary {
        label: "straight_line_register_only",
        span_count: 0,
        instruction_count: 0,
    };
    let mut straight_line_memory_effect = SerializableEffectGraphExecutableSpanLoweringClassSummary {
        label: "straight_line_memory_effect",
        span_count: 0,
        instruction_count: 0,
    };
    let mut straight_line_memory_read_effect = SerializableEffectGraphExecutableSpanLoweringClassSummary {
        label: "straight_line_memory_read_effect",
        span_count: 0,
        instruction_count: 0,
    };
    let mut straight_line_memory_write_effect = SerializableEffectGraphExecutableSpanLoweringClassSummary {
        label: "straight_line_memory_write_effect",
        span_count: 0,
        instruction_count: 0,
    };
    let mut straight_line_memory_read_write_effect = SerializableEffectGraphExecutableSpanLoweringClassSummary {
        label: "straight_line_memory_read_write_effect",
        span_count: 0,
        instruction_count: 0,
    };
    let mut straight_line_block_memory_effect = SerializableEffectGraphExecutableSpanLoweringClassSummary {
        label: "straight_line_block_memory_effect",
        span_count: 0,
        instruction_count: 0,
    };
    let mut first_memory_effect_tail = SerializableEffectGraphExecutableSpanLoweringClassSummary {
        label: "first_memory_effect_tail",
        span_count: 0,
        instruction_count: 0,
    };

    for span in bundle.executable_spans() {
        let summary = match span.lowering_class() {
            EffectGraphExecutableSpanLoweringClass::StraightLineRegisterOnly => &mut straight_line_register_only,
            EffectGraphExecutableSpanLoweringClass::StraightLineMemoryEffect => &mut straight_line_memory_effect,
            EffectGraphExecutableSpanLoweringClass::StraightLineMemoryReadEffect => &mut straight_line_memory_read_effect,
            EffectGraphExecutableSpanLoweringClass::StraightLineMemoryWriteEffect => &mut straight_line_memory_write_effect,
            EffectGraphExecutableSpanLoweringClass::StraightLineMemoryReadWriteEffect => &mut straight_line_memory_read_write_effect,
            EffectGraphExecutableSpanLoweringClass::StraightLineBlockMemoryEffect => &mut straight_line_block_memory_effect,
            EffectGraphExecutableSpanLoweringClass::FirstMemoryEffectTail => &mut first_memory_effect_tail,
        };
        summary.span_count = summary.span_count.saturating_add(1);
        summary.instruction_count = summary
            .instruction_count
            .saturating_add(u64::from(span.instruction_count()));
    }

    vec![
        straight_line_block_memory_effect,
        straight_line_memory_read_write_effect,
        straight_line_memory_write_effect,
        straight_line_memory_read_effect,
        straight_line_memory_effect,
        first_memory_effect_tail,
        straight_line_register_only,
    ]
}

impl From<RuntimeGbaEffectGraphBuildRangeStats> for SerializableRuntimeGbaEffectGraphBuildRangeStats {
    fn from(stats: RuntimeGbaEffectGraphBuildRangeStats) -> Self {
        Self {
            arm_range_count: stats.arm_range_count(),
            thumb_range_count: stats.thumb_range_count(),
            arm_seeded_range_count: stats.arm_seeded_range_count(),
            thumb_seeded_range_count: stats.thumb_seeded_range_count(),
            bytes_per_range: stats.bytes_per_range(),
        }
    }
}

impl From<&EffectGraphAuditSummary> for SerializableEffectGraphAuditSummary {
    fn from(summary: &EffectGraphAuditSummary) -> Self {
        Self {
            instruction_count: summary.instruction_count(),
            block_count: summary.block_count(),
            routine_candidate_count: summary.routine_candidate_count(),
            call_like_edge_count: summary.call_like_edge_count(),
            return_like_terminal_count: summary.return_like_terminal_count(),
            indirect_or_unknown_exit_count: summary.indirect_or_unknown_exit_count(),
            back_edge_count: summary.back_edge_count(),
            loop_candidate_count: summary.loop_candidate_count(),
            unknown_instruction_count: summary.unknown_instruction_count(),
            system_instruction_count: summary.system_instruction_count(),
            register_only_instruction_count: summary.register_only_instruction_count(),
            memory_read_instruction_count: summary.memory_read_instruction_count(),
            memory_write_instruction_count: summary.memory_write_instruction_count(),
            block_memory_instruction_count: summary.block_memory_instruction_count(),
            block_memory_read_instruction_count: summary.block_memory_read_instruction_count(),
            block_memory_write_instruction_count: summary.block_memory_write_instruction_count(),
            memory_effect_block_count: summary.memory_effect_block_count(),
            straight_line_optimizable_block_count: summary.straight_line_optimizable_block_count(),
            routine_optimizable_candidate_count: summary.routine_optimizable_candidate_count(),
        }
    }
}

pub fn run_gba_effect_graph_audit_command(arguments: impl IntoIterator<Item = String>) -> Result<()> {
    let options = parse_gba_effect_graph_audit_options(arguments)?;
    let rom_bytes = fs::read(&options.rom_path).with_context(|| format!("Failed to read ROM bytes from {}", options.rom_path.display()))?;
    let audited_byte_count = options
        .max_byte_count
        .unwrap_or(rom_bytes.len())
        .min(rom_bytes.len());
    let startup_analysis = build_runtime_gba_effect_graph_startup_analysis_with_seed_addresses(
        &rom_bytes,
        Some(audited_byte_count),
        &options.arm_seed_block_start_addresses,
        &options.thumb_seed_block_start_addresses,
    );
    let report = GbaEffectGraphAuditReport {
        rom_path: options.rom_path.display().to_string(),
        rom_byte_count: rom_bytes.len(),
        audited_byte_count,
        arm_seed_block_start_address_count: options.arm_seed_block_start_addresses.len(),
        thumb_seed_block_start_address_count: options.thumb_seed_block_start_addresses.len(),
        build_ranges: SerializableRuntimeGbaEffectGraphBuildRangeStats::from(startup_analysis.build_range_stats()),
        note: "Static linear ROM code-shape upper bound. Code/data separation, mode switching, and indirect targets require execution-seeded facts.",
        seed_containing_summaries: seed_containing_summaries(
            &startup_analysis,
            &options.arm_seed_block_start_addresses,
            &options.thumb_seed_block_start_addresses,
        ),
        seed_prepared_register_imports: seed_prepared_register_imports(
            &startup_analysis,
            &options.arm_seed_block_start_addresses,
            &options.thumb_seed_block_start_addresses,
        ),
        seed_prepared_block_memory_imports: seed_prepared_block_memory_imports(
            &startup_analysis,
            &options.arm_seed_block_start_addresses,
            &options.thumb_seed_block_start_addresses,
        ),
        arm_linear: SerializableEffectGraphAuditSummary::from(startup_analysis.arm_linear_summary()),
        arm_linear_bundle: SerializableEffectGraphBundleSummary::from_bundle_and_stats(
            startup_analysis.arm_linear_prepared_bundle(),
            startup_analysis.arm_linear_bundle_stats(),
        ),
        thumb_linear: SerializableEffectGraphAuditSummary::from(startup_analysis.thumb_linear_summary()),
        thumb_linear_bundle: SerializableEffectGraphBundleSummary::from_bundle_and_stats(
            startup_analysis.thumb_linear_prepared_bundle(),
            startup_analysis.thumb_linear_bundle_stats(),
        ),
    };

    print_gba_effect_graph_audit_report(&report);
    if let Some(json_output_path) = &options.json_output_path {
        write_json_report(json_output_path, &report)?;
    }

    Ok(())
}

fn parse_gba_effect_graph_audit_options(arguments: impl IntoIterator<Item = String>) -> Result<GbaEffectGraphAuditOptions> {
    let mut json_output_path = None;
    let mut max_byte_count = None;
    let mut rom_path = None;
    let mut arm_seed_block_start_addresses = Vec::new();
    let mut thumb_seed_block_start_addresses = Vec::new();

    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--arm-seed" => {
                arm_seed_block_start_addresses.push(parse_u64_address_argument(
                    &arguments.next().context("Missing address after --arm-seed.")?,
                    "--arm-seed",
                )?);
            }
            "--rom" => {
                rom_path = Some(PathBuf::from(arguments.next().context("Missing ROM path after --rom.")?));
            }
            "--thumb-seed" => {
                thumb_seed_block_start_addresses.push(parse_u64_address_argument(
                    &arguments
                        .next()
                        .context("Missing address after --thumb-seed.")?,
                    "--thumb-seed",
                )?);
            }
            "--max-bytes" => {
                max_byte_count = Some(parse_usize_argument(
                    &arguments
                        .next()
                        .context("Missing byte count after --max-bytes.")?,
                    "--max-bytes",
                )?);
            }
            "--json-out" => {
                json_output_path = Some(PathBuf::from(
                    arguments
                        .next()
                        .context("Missing output path after --json-out.")?,
                ));
            }
            "--help" | "-h" => {
                println!("{}", gba_effect_graph_audit_usage_text());
                std::process::exit(0);
            }
            other => bail!("Unsupported gba-effect-graph-audit argument: {other}\n{}", gba_effect_graph_audit_usage_text()),
        }
    }

    Ok(GbaEffectGraphAuditOptions {
        arm_seed_block_start_addresses,
        json_output_path,
        max_byte_count,
        rom_path: rom_path.context("Missing required --rom <path>.")?,
        thumb_seed_block_start_addresses,
    })
}

fn print_gba_effect_graph_audit_report(report: &GbaEffectGraphAuditReport) {
    println!("GBA effect graph audit: {}", report.rom_path);
    println!("ROM bytes: {} audited bytes: {}", report.rom_byte_count, report.audited_byte_count);
    if report.arm_seed_block_start_address_count != 0 || report.thumb_seed_block_start_address_count != 0 {
        println!(
            "Seed block starts: arm={} thumb={}",
            report.arm_seed_block_start_address_count, report.thumb_seed_block_start_address_count
        );
    }
    println!(
        "Build ranges: arm={} thumb={} seeded_arm={} seeded_thumb={} bytes_per_range={}",
        report.build_ranges.arm_range_count,
        report.build_ranges.thumb_range_count,
        report.build_ranges.arm_seeded_range_count,
        report.build_ranges.thumb_seeded_range_count,
        report.build_ranges.bytes_per_range
    );
    println!("Note: {}", report.note);
    if !report.seed_containing_summaries.is_empty() {
        println!(
            "Seed containing summaries: [{}]",
            seed_containing_summary_label(&report.seed_containing_summaries)
        );
    }
    if !report.seed_prepared_register_imports.is_empty() {
        println!(
            "Seed prepared register imports: [{}]",
            seed_prepared_register_import_label(&report.seed_prepared_register_imports)
        );
    }
    if !report.seed_prepared_block_memory_imports.is_empty() {
        println!(
            "Seed prepared block-memory imports: [{}]",
            seed_prepared_block_memory_import_label(&report.seed_prepared_block_memory_imports)
        );
    }
    print_summary("ARM linear", &report.arm_linear);
    print_bundle_summary("ARM linear bundle", &report.arm_linear_bundle);
    print_summary("Thumb linear", &report.thumb_linear);
    print_bundle_summary("Thumb linear bundle", &report.thumb_linear_bundle);
}

fn print_summary(
    label: &str,
    summary: &SerializableEffectGraphAuditSummary,
) {
    println!(
        "{}: instructions={} blocks={} routines={} loops={} calls={} returns={} indirect_or_unknown={} straight_blocks={} routine_candidates={} reg={} mem_r={} mem_w={} block_mem={} block_mem_r={} block_mem_w={} unknown={} system={}",
        label,
        summary.instruction_count,
        summary.block_count,
        summary.routine_candidate_count,
        summary.loop_candidate_count,
        summary.call_like_edge_count,
        summary.return_like_terminal_count,
        summary.indirect_or_unknown_exit_count,
        summary.straight_line_optimizable_block_count,
        summary.routine_optimizable_candidate_count,
        summary.register_only_instruction_count,
        summary.memory_read_instruction_count,
        summary.memory_write_instruction_count,
        summary.block_memory_instruction_count,
        summary.block_memory_read_instruction_count,
        summary.block_memory_write_instruction_count,
        summary.unknown_instruction_count,
        summary.system_instruction_count,
    );
}

fn print_bundle_summary(
    label: &str,
    summary: &SerializableEffectGraphBundleSummary,
) {
    println!(
        "{}: generation={} summaries={} dependencies={} lookup_records={} executable_spans={} executable_effect_blocks={} dense_effect_blocks={} mixed_effect_blocks={} executor_contracts={} bulk_memory_plans={} lowerings=[{}] patterns=[{}] effect_block_patterns=[{}] executor_kinds=[{}] bulk_plan_kinds=[{}] first_summary_usable={}",
        label,
        summary.generation,
        summary.summary_count,
        summary.dependency_count,
        summary.lookup_record_count,
        summary.executable_span_count,
        summary.executable_effect_block_count,
        summary.dense_executable_effect_block_count,
        summary.mixed_executable_effect_block_count,
        summary.dense_memory_executor_contract_count,
        summary.bulk_memory_plan_count,
        executable_span_lowering_class_summary_label(&summary.executable_span_lowering_classes),
        executable_span_memory_effect_pattern_summary_label(&summary.executable_span_memory_effect_patterns),
        executable_span_memory_effect_pattern_summary_label(&summary.executable_effect_block_memory_effect_patterns),
        dense_memory_executor_contract_kind_summary_label(&summary.dense_memory_executor_contract_kinds),
        bulk_memory_plan_kind_summary_label(&summary.bulk_memory_plan_kinds),
        summary.first_summary_usable
    );
}

fn executable_span_lowering_class_summary_label(summaries: &[SerializableEffectGraphExecutableSpanLoweringClassSummary]) -> String {
    let labels: Vec<_> = summaries
        .iter()
        .filter(|summary| summary.span_count != 0)
        .map(|summary| format!("{}={}/{}", summary.label, summary.span_count, summary.instruction_count))
        .collect();
    if labels.is_empty() { String::from("none") } else { labels.join(",") }
}

fn executable_span_memory_effect_pattern_summary_label(summaries: &[SerializableEffectGraphExecutableSpanMemoryEffectPatternSummary]) -> String {
    let labels: Vec<_> = summaries
        .iter()
        .filter(|summary| summary.span_count != 0)
        .map(|summary| format!("{}={}/{}", summary.label, summary.span_count, summary.instruction_count))
        .collect();
    if labels.is_empty() { String::from("none") } else { labels.join(",") }
}

fn dense_memory_executor_contract_kind_summary_label(summaries: &[SerializableEffectGraphDenseMemoryExecutorContractKindSummary]) -> String {
    let labels: Vec<_> = summaries
        .iter()
        .filter(|summary| summary.contract_count != 0)
        .map(|summary| format!("{}={}/{}", summary.label, summary.contract_count, summary.instruction_count))
        .collect();
    if labels.is_empty() { String::from("none") } else { labels.join(",") }
}

fn bulk_memory_plan_kind_summary_label(summaries: &[SerializableEffectGraphBulkMemoryPlanKindSummary]) -> String {
    let labels: Vec<_> = summaries
        .iter()
        .filter(|summary| summary.plan_count != 0)
        .map(|summary| format!("{}={}/{}b", summary.label, summary.plan_count, summary.byte_count))
        .collect();
    if labels.is_empty() { String::from("none") } else { labels.join(",") }
}

fn seed_containing_summary_label(summaries: &[SerializableSeedContainingSummary]) -> String {
    let labels: Vec<_> = summaries
        .iter()
        .map(|summary| {
            format!(
                "{}:{} in {}..{} ops={} mem_ops={} pattern={} first_mem={:?} straight={}",
                summary.execution_mode,
                summary.requested_address,
                summary.entry_address,
                summary.end_address_exclusive,
                summary.instruction_count,
                summary.memory_effect_instruction_count,
                summary.memory_effect_pattern,
                summary.first_memory_effect_address,
                summary.straight_line_optimizable,
            )
        })
        .collect();
    if labels.is_empty() { String::from("none") } else { labels.join(",") }
}

fn seed_prepared_register_import_label(imports: &[SerializablePreparedRegisterImport]) -> String {
    let labels: Vec<_> = imports
        .iter()
        .map(|entry_import| format!("{}:{} ops={}", entry_import.execution_mode, entry_import.address, entry_import.op_count))
        .collect();
    if labels.is_empty() { String::from("none") } else { labels.join(",") }
}

fn seed_prepared_block_memory_import_label(imports: &[SerializablePreparedBlockMemoryImport]) -> String {
    let labels: Vec<_> = imports
        .iter()
        .map(|entry_import| {
            format!(
                "{}:{} kind={} ops={} bytes={} mask={} slots={} base={:?}->{:?} inc={} pre={} wb={}",
                entry_import.execution_mode,
                entry_import.address,
                entry_import.kind,
                entry_import.op_count,
                entry_import.transfer_byte_count,
                entry_import.data_register_mask,
                entry_import.ordered_data_register_slots,
                entry_import.source_base_register_index,
                entry_import.destination_base_register_index,
                entry_import.block_transfer_increments_address,
                entry_import.block_transfer_pre_indexes,
                entry_import.block_transfer_writes_back,
            )
        })
        .collect();
    if labels.is_empty() { String::from("none") } else { labels.join(",") }
}

fn write_json_report(
    output_path: &Path,
    report: &GbaEffectGraphAuditReport,
) -> Result<()> {
    if let Some(parent_directory) = output_path
        .parent()
        .filter(|parent_directory| !parent_directory.as_os_str().is_empty())
    {
        fs::create_dir_all(parent_directory).with_context(|| format!("Failed to create report directory {}", parent_directory.display()))?;
    }

    let mut output_file = fs::File::create(output_path).with_context(|| format!("Failed to create report file {}", output_path.display()))?;
    let json_bytes = serde_json::to_vec_pretty(report).context("Failed to serialize effect graph audit report.")?;
    output_file
        .write_all(&json_bytes)
        .with_context(|| format!("Failed to write effect graph audit report {}", output_path.display()))?;
    println!("Wrote GBA effect graph audit report to {}", output_path.display());
    Ok(())
}

fn parse_usize_argument(
    raw_value: &str,
    argument_name: &str,
) -> Result<usize> {
    raw_value
        .parse::<usize>()
        .with_context(|| format!("Failed to parse {argument_name} value '{raw_value}' as an unsigned integer."))
}

fn parse_u64_address_argument(
    raw_value: &str,
    argument_name: &str,
) -> Result<u64> {
    let trimmed_value = raw_value.trim();
    let hex_value = trimmed_value
        .strip_prefix("0x")
        .or_else(|| trimmed_value.strip_prefix("0X"));
    match hex_value {
        Some(hex_value) => u64::from_str_radix(hex_value, 16).with_context(|| format!("Failed to parse {argument_name} value '{raw_value}' as a hex address.")),
        None => trimmed_value
            .parse::<u64>()
            .with_context(|| format!("Failed to parse {argument_name} value '{raw_value}' as an unsigned address.")),
    }
}

fn gba_effect_graph_audit_usage_text() -> &'static str {
    "Usage: app-headless gba-effect-graph-audit --rom <path> [--max-bytes <count>] [--arm-seed <address>] [--thumb-seed <address>] [--json-out <path>]"
}
