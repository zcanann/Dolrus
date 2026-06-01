use common_errors::DolrusError;
use common_types::ArenaHandle;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode};
use emulation_arm_interpreter::ThumbAddressOperationEffect;
use emulation_arm_interpreter::ThumbDataProcessingEffect;
use emulation_common_effect_graph_pipeline::{
    EffectGraphBulkMemoryPlan, EffectGraphBulkMemoryPlanKind, EffectGraphBulkMemoryPlans, EffectGraphDenseMemoryExecutorContracts, EffectGraphExecutableRegion,
    EffectGraphExecutableRegionMutability, EffectGraphInstructionClass, EffectGraphInstructionEdges, EffectGraphInstructionFacts, EffectGraphMemoryEffectKind,
    EffectGraphMemoryEffectLayout, EffectGraphMemoryOperandShape, EffectGraphNormalizedRegion, EffectGraphPreparedExitContract, EffectInstructionSet,
    build_effect_graph_audit, build_effect_graph_summary_bundle_from_blocks,
};
use emulation_gba_audio::GbaAudioStereoSample;
use emulation_gba_cartridge::GbaCartridgeHeader;
use emulation_gba_dma::GbaDmaChannelId;
use emulation_gba_interrupts::{GbaInterruptKind, request_interrupt};
use emulation_gba_io::{
    GBA_IO_REGISTER_DISPCNT_OFFSET, GBA_IO_REGISTER_DISPSTAT_OFFSET, GBA_IO_REGISTER_DMA1CNT_HI_OFFSET, GBA_IO_REGISTER_DMA2CNT_HI_OFFSET,
    GBA_IO_REGISTER_DMA2CNT_LO_OFFSET, GBA_IO_REGISTER_DMA3CNT_HI_OFFSET, GBA_IO_REGISTER_DMA3CNT_LO_OFFSET, GBA_IO_REGISTER_DMA3SAD_LO_OFFSET,
    GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_JOYCNT_OFFSET, GBA_IO_REGISTER_KEYCNT_OFFSET,
    GBA_IO_REGISTER_KEYINPUT_OFFSET, GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND1CNT_X_OFFSET, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET, GBA_IO_REGISTER_TM0CNT_HI_OFFSET, GBA_IO_REGISTER_TM0CNT_LO_OFFSET,
    GBA_IO_REGISTER_VCOUNT_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET,
};
use emulation_gba_serial::{GbaSerialStepOutcome, GbaSerialTransferRequest};
use emulation_gba_timers::GbaTimerId;

use crate::gba_machine_arm7tdmi_performance_counters::{
    GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_ACTIVATION_MISS_THUMB_PC_SAMPLE_FLAG, GbaMachineArm7tdmiPreparedBlockMemoryRuntimeGuardReason,
    GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason, GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason,
    GbaMachineArm7tdmiPreparedEffectBlockActivationMissReason, GbaMachineArm7tdmiPreparedEffectBlockEntryClass,
    GbaMachineArm7tdmiPreparedEffectBlockFallbackReason, GbaMachineArm7tdmiPreparedRuntimeSuppressionReason,
    GbaMachineArm7tdmiPreparedRuntimeSuppressionSource, GbaMachineArm7tdmiRejectedProofRuntimeFlushReason,
};

use super::super::{
    GbaMachine, GbaMachineArm7tdmiBulkMemoryPlanImport, GbaMachineArm7tdmiPreparedBlockMemoryEntryImport, GbaMachineArm7tdmiPreparedControlEntryImport,
    GbaMachineArm7tdmiPreparedMemoryEntryKind, GbaMachineArm7tdmiPreparedRegisterEntryImport,
    arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep,
    arm7tdmi_bulk_memory_plan_guard::GbaMachineArm7tdmiBulkMemoryPlanGuardResult,
    arm7tdmi_decode_cache::DecodedHandlerKind,
    arm7tdmi_effect_block::{
        GbaMachineArm7tdmiExecutableEffectBlockRun, GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport, GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
        GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute, GbaMachineArm7tdmiPreparedPayloadImportBatchGroup, GbaMachineArm7tdmiPreparedPayloadImports,
        GbaMachineArm7tdmiPreparedRegisterEffectOp, GbaMachineArm7tdmiPreparedRegisterEffectPayload,
    },
    arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState,
    arm7tdmi_prepared_runtime_window_lease::{GbaMachineArm7tdmiPreparedRuntimeWindowLease, GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind},
    arm7tdmi_prepared_static_entry_contract::{
        GbaMachineArm7tdmiPreparedStaticBlockEntrySource, GbaMachineArm7tdmiPreparedStaticEntryContract,
        GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice,
    },
    arm7tdmi_rom_block_warmup::GbaMachineArm7tdmiRomBlockWarmupCandidate,
    arm7tdmi_standard_execution_source::GbaMachineArm7tdmiStandardExecutionSource,
    dma_service::GbaMachineDmaServiceSummary,
};
use super::{
    GbaMachineArm7tdmiInstructionExecutionSource, GbaMachineInstructionRuntimeWindow, GbaMachineLocalQuietWindowProof, GbaMachineRuntimeBoundary,
    GbaMachineRuntimeBoundaryAccumulator, GbaMachineRuntimeBoundaryReason, GbaMachineRuntimeBoundaryReasonSet, GbaMachineRuntimeDeadlineBoundaryCacheEntry,
    GbaMachineRuntimeDeadlineSource, arm7tdmi_instruction_execution_source_for_current_execution, consume_cycles_until_irq_entry_deadline_if_due,
    consume_machine_active_cycles, exact_eventless_runtime_boundary_is_due, instruction_audio_mmio_replay_is_allowed,
    instruction_source_can_carry_runtime_quiet_window, instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store,
    instruction_source_can_carry_runtime_quiet_window_with_safe_io_store, instruction_source_is_dma_quiet, instruction_source_is_runtime_prebatchable,
    low_power_wake_cycles_until_next_runtime_boundary, machine_local_runtime_quiet_window, next_eventless_runtime_boundary, next_scheduler_runtime_boundary,
    overrun_runtime_quiet_window_without_audio_replay, record_runtime_boundary_candidate, resolve_eventless_runtime_advance_cycle_count,
    runtime_boundary_candidate, service_exact_runtime_boundary_cycle, service_instruction_runtime_boundaries, service_overrun_runtime_step_cycles,
    service_runtime_step_cycles, service_runtime_step_cycles_with_proven_quiet_window, step_runtime_hardware_chunk, try_advance_runtime_eventlessly,
};
use crate::{
    GbaMachineArm7tdmiPerformanceHandlerKind, GbaMachineArm7tdmiRuntimeBoundaryLiveReconcileSource, GbaMachineRuntimeBoundaryDiagnosticReason,
    gba_machine_arm7tdmi_instruction_step::{GbaMachineArm7tdmiInstructionExecutionOutcome, GbaMachineArm7tdmiInstructionStep},
};

const AUDIO_CONTROL_HALFWORD_STORE_OPCODE: u32 = 0xE1C0_10B0;
const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;
const GBA_RTC_SECOND_CYCLE_COUNT: u32 = 16_777_216;

fn prepared_static_block_entry_source_for_current_execution(machine: &mut GbaMachine) -> GbaMachineArm7tdmiPreparedStaticBlockEntrySource {
    arm7tdmi_instruction_execution_source_for_current_execution(machine)
        .expect("expected instruction source")
        .prepared_static_block_entry_source()
        .expect("expected prepared static block entry source")
}

fn prepared_static_block_entry_source_for_current_execution_without_recording_lookup(
    machine: &mut GbaMachine
) -> GbaMachineArm7tdmiPreparedStaticBlockEntrySource {
    super::prepared_static_instruction_execution_source_for_current_execution_without_recording_lookup(machine)
        .expect("expected prepared static source lookup")
        .expect("expected prepared static source")
        .prepared_static_block_entry_source()
        .expect("expected prepared static block entry source")
}

fn prepared_static_block_entry_source_for_execution_address(
    machine: &GbaMachine,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
) -> GbaMachineArm7tdmiPreparedStaticBlockEntrySource {
    let execution_block_handle = machine.execution_block_handle_for_execution_address(instruction_address, execution_mode);
    assert!(!execution_block_handle.is_dummy());
    machine
        .static_prepared_execution_block_entry_source_for_execution_block_handle(instruction_address, execution_mode, execution_block_handle)
        .expect("expected prepared static source")
}

fn execute_prepared_static_span_run_for_source(
    machine: &mut GbaMachine,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    cycle_budget: u32,
) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
    let Some(span_run_contract) = super::prepared_static_execution_block_span_run_contract_for_source(
        machine,
        prepared_static_source,
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(cycle_budget),
    ) else {
        return Ok(None);
    };
    super::execute_prepared_static_execution_block_span_run(machine, span_run_contract)
}

fn prepared_static_entry_contract_for_source(
    machine: &GbaMachine,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    cycle_budget: u32,
) -> GbaMachineArm7tdmiPreparedStaticEntryContract {
    let span_run_contract = super::prepared_static_execution_block_span_run_contract_for_source(
        machine,
        prepared_static_source,
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(cycle_budget),
    )
    .expect("expected prepared span run contract");
    let entry_member = span_run_contract.span().member_at_offset(0);
    span_run_contract.entry_contract(entry_member, cycle_budget)
}

fn execute_prepared_static_span_run_for_current_execution(
    machine: &mut GbaMachine,
    cycle_budget: u32,
) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(machine);
    execute_prepared_static_span_run_for_source(machine, prepared_static_source, cycle_budget)
}

#[test]
fn prepared_static_span_run_with_entry_source_guard_rejects_stale_entry_source() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        1,
    )]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS + 2);
    let stale_prepared_static_source = prepared_static_block_entry_source_for_execution_address(&machine, ENTRY_ADDRESS, ArmExecutionMode::Thumb);
    let span_run_contract = super::prepared_static_execution_block_span_run_contract_for_source(
        &machine,
        stale_prepared_static_source,
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(16),
    )
    .expect("expected stale prepared span run contract");

    let prepared_run_step = super::execute_prepared_static_execution_block_span_run_with_entry_source_guard(&mut machine, span_run_contract)
        .expect("stale prepared entry source should be rejected without error");

    assert!(prepared_run_step.is_none());
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 6
    );
}

#[test]
fn prepared_effect_block_source_is_selected_by_current_pc() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x1C00u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .stage_and_import_arm7tdmi_rom_block_cache_for_execution_candidate(GbaMachineArm7tdmiRomBlockWarmupCandidate::new(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            4,
        ))
        .unwrap();
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        4,
    )]);
    machine.clear_active_arm7tdmi_block_cursor();
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();

    let prepared_static_source = instruction_source
        .prepared_static_block_entry_source()
        .expect("expected PC-keyed prepared effect block source");
    assert_eq!(prepared_static_source.instruction_address(), ENTRY_ADDRESS);
    assert_eq!(prepared_static_source.execution_mode(), ArmExecutionMode::Thumb);
    assert!(!prepared_static_source.execution_block_handle().is_dummy());
    assert_eq!(prepared_static_source.op_count(), 4);
    assert!(!prepared_static_source.span_head().is_dummy());
    assert_eq!(
        prepared_static_source
            .span_head()
            .member()
            .instruction_address(),
        ENTRY_ADDRESS
    );
    assert_eq!(prepared_static_source.span_head().member().op_count(), 4);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_lookup_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_hit_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_activation_miss_count(), 0);
}

#[test]
fn prepared_register_entry_source_executes_multi_op_thumb_payload_without_span_member_dispatch() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x1C00u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .stage_and_import_arm7tdmi_rom_block_cache_for_execution_candidate(GbaMachineArm7tdmiRomBlockWarmupCandidate::new(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            4,
        ))
        .unwrap();
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        4,
    )]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();
    let prepared_static_source = instruction_source
        .prepared_static_block_entry_source()
        .expect("expected PC-keyed prepared register source");
    let run_contract = super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::from_prepared_static_source_after_entry_source_guard(
        &mut machine,
        prepared_static_source,
        ArenaHandle::dummy(),
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(64),
    )
    .expect("expected prepared register entry run contract");
    assert!(matches!(
        run_contract,
        super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::RegisterEntry(_)
    ));
    let super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::RegisterEntry(register_run_contract) = &run_contract else {
        panic!("expected prepared register entry run contract");
    };
    assert!(register_run_contract.has_cached_payload_handle());
    assert!(!register_run_contract.has_uncached_inline_payload());
    let prepared_run_step = super::execute_prepared_static_foreground_execution_block_run_after_entry_source_guard(&mut machine, &run_contract)
        .unwrap()
        .expect("expected prepared register entry run to execute")
        .into_active_block_tail_run_step();

    assert_eq!(prepared_run_step.executed_instruction_count(), 4);
    assert_eq!(machine.arm7tdmi_prepared_register_payload_execution_count(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 12
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 4);
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_instruction_count(), 4);
    assert_eq!(counters.prepared_static_execution_block_span_block_count(), 1);
    assert_eq!(
        counters.prepared_effect_block_entry_execution_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload.index()],
        1
    );
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_register_entry_source_executes_adjacent_thumb_payloads_without_span_member_dispatch() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[8..10].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 2),
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new(ENTRY_ADDRESS + 4, ArmExecutionMode::Thumb, 2),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();
    let prepared_static_source = instruction_source
        .prepared_static_block_entry_source()
        .expect("expected PC-keyed prepared register source");
    let run_contract = super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::from_prepared_static_source_after_entry_source_guard(
        &mut machine,
        prepared_static_source,
        ArenaHandle::dummy(),
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(64),
    )
    .expect("expected prepared register chain run contract");
    assert!(matches!(
        run_contract,
        super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::RegisterEntry(_)
    ));
    let super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::RegisterEntry(register_run_contract) = &run_contract else {
        panic!("expected prepared register chain run contract");
    };
    assert!(register_run_contract.has_cached_payload_handle());
    assert!(!register_run_contract.has_uncached_inline_payload());
    let prepared_run_step = super::execute_prepared_static_foreground_execution_block_run_after_entry_source_guard(&mut machine, &run_contract)
        .unwrap()
        .expect("expected prepared register chain run to execute")
        .into_active_block_tail_run_step();

    assert_eq!(prepared_run_step.executed_instruction_count(), 4);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 2);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 4);
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_instruction_count(), 4);
    assert_eq!(counters.prepared_static_execution_block_span_block_count(), 2);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_effect_block_source_suppresses_unprofitable_scalar_singletons_at_lookup() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .stage_and_import_arm7tdmi_rom_block_cache_for_execution_candidate(GbaMachineArm7tdmiRomBlockWarmupCandidate::new(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            2,
        ))
        .unwrap();
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        2,
    )]);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    assert!(
        super::prepared_static_instruction_execution_source_for_address_and_mode(
            &mut machine,
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            super::GbaMachineArm7tdmiPreparedStaticLookupRecording::RecordHitAndMiss,
        )
        .is_none()
    );

    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_lookup_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_hit_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_activation_miss_count(), 1);
    assert_eq!(
        counters.prepared_effect_block_entry_activation_miss_reason_counts()
            [GbaMachineArm7tdmiPreparedEffectBlockActivationMissReason::RuntimeSuppressed.index()],
        1
    );
    assert_eq!(
        counters.prepared_effect_block_entry_runtime_suppression_reason_counts()
            [GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::PreparedBackendDeclined.index()],
        1
    );
    assert!(machine.prepared_static_runtime_is_suppressed_for_execution_address(ENTRY_ADDRESS, ArmExecutionMode::Thumb));
}

#[test]
fn prepared_effect_block_source_suppresses_unprofitable_scalar_singletons_on_silent_lookup() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .stage_and_import_arm7tdmi_rom_block_cache_for_execution_candidate(GbaMachineArm7tdmiRomBlockWarmupCandidate::new(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            2,
        ))
        .unwrap();
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        2,
    )]);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let instruction_source = super::silent_prepared_static_instruction_execution_source_for_address_and_mode_when_entries_exist(
        &mut machine,
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
    );

    assert!(instruction_source.is_none());

    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_lookup_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_hit_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_activation_miss_count(), 0);
    assert_eq!(
        counters.prepared_effect_block_entry_runtime_suppression_reason_counts()
            [GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::PreparedBackendDeclined.index()],
        0
    );
    assert!(machine.prepared_static_runtime_is_suppressed_for_execution_address(ENTRY_ADDRESS, ArmExecutionMode::Thumb));
}

#[test]
fn prepared_effect_block_source_keeps_dynamic_control_singletons_available_at_lookup() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    let payload_imports = machine.build_static_arm7tdmi_prepared_payload_imports(
        &[],
        &[],
        &[
            GbaMachineArm7tdmiPreparedControlEntryImport::new_terminal_branch(
                ENTRY_ADDRESS,
                ArmExecutionMode::Thumb,
                1,
                EffectGraphPreparedExitContract::unconditional_branch(u64::from(ENTRY_ADDRESS), 0xE7FE, u64::from(ENTRY_ADDRESS + 4)),
            ),
        ],
    );
    machine.import_static_arm7tdmi_prepared_payloads(&payload_imports);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    assert!(
        super::prepared_static_instruction_execution_source_for_address_and_mode(
            &mut machine,
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            super::GbaMachineArm7tdmiPreparedStaticLookupRecording::RecordHitAndMiss,
        )
        .is_some()
    );

    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_lookup_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_hit_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_activation_miss_count(), 0);
    assert_eq!(
        counters.prepared_effect_block_entry_runtime_suppression_reason_counts()
            [GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::PreparedBackendDeclined.index()],
        0
    );
}

#[test]
fn prepared_effect_block_source_ignores_unprepared_register_run_at_current_pc() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .arm7tdmi_block_store
        .record_unprepared_static_arm7tdmi_effect_block_run_for_test(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(1).unwrap(),
        );
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();

    assert!(!matches!(
        instruction_source,
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(_)
    ));
    assert_eq!(
        machine.prepared_register_entry_op_count_for_execution_address(ENTRY_ADDRESS, ArmExecutionMode::Thumb),
        0
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_lookup_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_hit_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_activation_miss_count(), 1);
    assert_eq!(
        counters.prepared_effect_block_entry_activation_miss_reason_counts()
            [GbaMachineArm7tdmiPreparedEffectBlockActivationMissReason::PreparedEntryEmpty.index()],
        1
    );
    assert_eq!(
        counters.prepared_effect_block_entry_activation_miss_reason_pc_addresses()
            [GbaMachineArm7tdmiPreparedEffectBlockActivationMissReason::PreparedEntryEmpty.index()][0],
        ENTRY_ADDRESS | GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_ACTIVATION_MISS_THUMB_PC_SAMPLE_FLAG
    );
    assert_eq!(
        counters.prepared_effect_block_entry_activation_miss_reason_pc_counts()
            [GbaMachineArm7tdmiPreparedEffectBlockActivationMissReason::PreparedEntryEmpty.index()][0],
        1
    );
}

#[test]
fn prepared_effect_block_source_records_non_static_activation_miss() {
    let mut machine = GbaMachine::new().unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let instruction_source = super::prepared_static_instruction_execution_source_for_address_and_mode(
        &mut machine,
        0x0200_0000,
        ArmExecutionMode::Thumb,
        super::GbaMachineArm7tdmiPreparedStaticLookupRecording::RecordHitAndMiss,
    );

    assert!(instruction_source.is_none());
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_lookup_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_hit_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_activation_miss_count(), 1);
    assert_eq!(
        counters.prepared_effect_block_entry_activation_miss_reason_counts()
            [GbaMachineArm7tdmiPreparedEffectBlockActivationMissReason::NonStaticAddress.index()],
        1
    );
    assert_eq!(
        counters.prepared_effect_block_entry_activation_miss_reason_pc_addresses()
            [GbaMachineArm7tdmiPreparedEffectBlockActivationMissReason::NonStaticAddress.index()][0],
        0x0200_0000 | GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_ACTIVATION_MISS_THUMB_PC_SAMPLE_FLAG
    );
    assert_eq!(
        counters.prepared_effect_block_entry_activation_miss_reason_pc_counts()
            [GbaMachineArm7tdmiPreparedEffectBlockActivationMissReason::NonStaticAddress.index()][0],
        1
    );
}

#[test]
fn prepared_effect_block_source_skips_empty_image_probe_on_current_execution_hot_path() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();

    assert!(!matches!(
        instruction_source,
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(_)
            | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntryAfterCurrentExecutionGuard(_)
            | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(_)
            | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTailAfterCurrentExecutionGuard(_)
    ));
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_lookup_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_hit_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_activation_miss_count(), 0);
}

#[test]
fn prepared_effect_block_source_suppresses_shared_image_execution_block_misses_after_first_lookup() {
    let source_machine = GbaMachine::new().unwrap();
    let payload_imports = source_machine.build_static_arm7tdmi_prepared_payload_imports(
        &[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            1,
        )],
        &[],
        &[],
    );
    let payload_import_summary = payload_imports.summary();
    let imported_image = GbaMachine::build_static_arm7tdmi_imported_prepared_image_from_payload_batch_groups_with_identity(
        [GbaMachineArm7tdmiPreparedPayloadImportBatchGroup::new(
            vec![payload_imports],
            1,
        )],
        payload_import_summary,
        source_machine.static_arm7tdmi_prepared_image_identity(),
    );

    let mut machine = GbaMachine::new().unwrap();
    assert!(machine.install_static_arm7tdmi_imported_prepared_image(imported_image));
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    assert!(
        super::prepared_static_instruction_execution_source_for_address_and_mode(
            &mut machine,
            0x0800_0002,
            ArmExecutionMode::Thumb,
            super::GbaMachineArm7tdmiPreparedStaticLookupRecording::RecordHitAndMiss,
        )
        .is_none()
    );
    assert!(
        super::prepared_static_instruction_execution_source_for_address_and_mode(
            &mut machine,
            0x0800_0002,
            ArmExecutionMode::Thumb,
            super::GbaMachineArm7tdmiPreparedStaticLookupRecording::RecordHitAndMiss,
        )
        .is_none()
    );

    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_lookup_count(), 2);
    assert_eq!(counters.prepared_effect_block_entry_hit_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_activation_miss_count(), 2);
    assert_eq!(
        counters.prepared_effect_block_entry_activation_miss_reason_counts()
            [GbaMachineArm7tdmiPreparedEffectBlockActivationMissReason::RuntimeSuppressed.index()],
        1
    );
    assert_eq!(
        counters.prepared_effect_block_entry_activation_miss_reason_counts()
            [GbaMachineArm7tdmiPreparedEffectBlockActivationMissReason::ExecutionBlockMissing.index()],
        1
    );
    assert_eq!(
        counters.prepared_effect_block_entry_runtime_suppression_reason_counts()
            [GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::ExecutionBlockMissing.index()],
        1
    );
}

#[test]
fn prepared_effect_block_source_skips_known_runtime_suppressed_miss_on_hot_path() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut machine = GbaMachine::new().unwrap();
    machine.record_prepared_static_execution_block_missing_until_suppressed(ENTRY_ADDRESS, ArmExecutionMode::Thumb);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    assert!(
        super::prepared_static_instruction_execution_source_for_address_and_mode(
            &mut machine,
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            super::GbaMachineArm7tdmiPreparedStaticLookupRecording::RecordMissOnly,
        )
        .is_none()
    );

    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_lookup_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_hit_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_activation_miss_count(), 0);
    assert_eq!(
        counters.prepared_effect_block_entry_activation_miss_reason_counts()
            [GbaMachineArm7tdmiPreparedEffectBlockActivationMissReason::RuntimeSuppressed.index()],
        0
    );
    assert_eq!(
        counters.prepared_effect_block_entry_runtime_suppression_reason_counts()
            [GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::ExecutionBlockMissing.index()],
        0
    );
}

#[test]
fn prepared_effect_block_source_does_not_suppress_local_execution_block_misses() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut machine = GbaMachine::new().unwrap();
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        1,
    )]);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    assert!(
        super::prepared_static_instruction_execution_source_for_address_and_mode(
            &mut machine,
            ENTRY_ADDRESS + 2,
            ArmExecutionMode::Thumb,
            super::GbaMachineArm7tdmiPreparedStaticLookupRecording::RecordHitAndMiss,
        )
        .is_none()
    );
    assert!(
        super::prepared_static_instruction_execution_source_for_address_and_mode(
            &mut machine,
            ENTRY_ADDRESS + 2,
            ArmExecutionMode::Thumb,
            super::GbaMachineArm7tdmiPreparedStaticLookupRecording::RecordHitAndMiss,
        )
        .is_none()
    );

    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_lookup_count(), 2);
    assert_eq!(counters.prepared_effect_block_entry_hit_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_activation_miss_count(), 2);
    assert_eq!(
        counters.prepared_effect_block_entry_activation_miss_reason_counts()
            [GbaMachineArm7tdmiPreparedEffectBlockActivationMissReason::ExecutionBlockMissing.index()],
        2
    );
    assert_eq!(
        counters.prepared_effect_block_entry_activation_miss_reason_counts()
            [GbaMachineArm7tdmiPreparedEffectBlockActivationMissReason::RuntimeSuppressed.index()],
        0
    );
    assert_eq!(
        counters.prepared_effect_block_entry_runtime_suppression_reason_counts()
            [GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::ExecutionBlockMissing.index()],
        0
    );
}

#[test]
fn active_tail_source_skips_recording_known_suppressed_prepared_probe() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C49u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x1C92u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .activate_arm7tdmi_block_tail_cursor_for_execution(ArmExecutionMode::Thumb, ENTRY_ADDRESS)
        .unwrap()
        .expect("active tail cursor");
    machine.record_prepared_static_execution_block_missing_until_suppressed(ENTRY_ADDRESS, ArmExecutionMode::Thumb);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();

    assert!(
        matches!(
            instruction_source,
            GbaMachineArm7tdmiInstructionExecutionSource::ActiveBlockTail(_)
                | GbaMachineArm7tdmiInstructionExecutionSource::TrustedActiveBlockTail(_)
                | GbaMachineArm7tdmiInstructionExecutionSource::RuntimeSafeActiveBlockTail { .. }
        ),
        "{instruction_source:?}"
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_lookup_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_hit_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_activation_miss_count(), 0);
    assert_eq!(
        counters.prepared_effect_block_entry_runtime_suppression_reason_counts()
            [GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::ExecutionBlockMissing.index()],
        0
    );
}

#[test]
fn prepared_effect_block_source_prefers_memory_entry_over_register_entry_at_same_pc() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6001u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        2,
    )]);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_kind(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
        2,
    )]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);

    let instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();

    let prepared_static_source = instruction_source
        .prepared_static_block_entry_source()
        .expect("expected prepared memory entry to outrank prepared register entry");
    assert_eq!(prepared_static_source.instruction_address(), ENTRY_ADDRESS);
    assert_eq!(prepared_static_source.execution_mode(), ArmExecutionMode::Thumb);
    assert!(!prepared_static_source.execution_block_handle().is_dummy());
    assert_eq!(
        machine
            .execution_block_for_execution_block_handle(prepared_static_source.execution_block_handle())
            .prepared_memory_entry()
            .kind(),
        GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory
    );
    assert_eq!(prepared_static_source.op_count(), 2);
}

#[test]
fn prepared_effect_block_source_skips_static_lookup_miss_outside_rom_window_on_hot_path() {
    let mut machine = GbaMachine::new().unwrap();
    initialize_arm7tdmi_instruction_execution(&mut machine, 0x0000_01A0);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();

    assert!(matches!(
        instruction_source,
        GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(_) | GbaMachineArm7tdmiInstructionExecutionSource::Standard
    ));
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_lookup_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_hit_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_activation_miss_count(), 0);
    assert_eq!(
        counters.prepared_effect_block_entry_activation_miss_reason_counts()
            [GbaMachineArm7tdmiPreparedEffectBlockActivationMissReason::NonStaticAddress.index()],
        0
    );
}

#[test]
fn prepared_effect_block_source_is_suppressed_after_runtime_rejects_and_reopened_after_success() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x1C00u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .stage_and_import_arm7tdmi_rom_block_cache_for_execution_candidate(GbaMachineArm7tdmiRomBlockWarmupCandidate::new(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            4,
        ))
        .unwrap();
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        4,
    )]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);

    assert!(
        super::prepared_static_instruction_execution_source_for_current_execution_without_recording_lookup(&mut machine)
            .unwrap()
            .is_some()
    );

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    for _ in 0..8 {
        machine.record_prepared_static_entry_runtime_reject_for_source(prepared_static_source, 64);
    }
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();
    assert!(
        super::prepared_static_instruction_execution_source_for_address_and_mode(
            &mut machine,
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            super::GbaMachineArm7tdmiPreparedStaticLookupRecording::RecordHitAndMiss,
        )
        .is_none()
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(
        counters.prepared_effect_block_entry_runtime_suppression_reason_counts()
            [GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::PreparedBackendDeclined.index()],
        1
    );

    let entry_contract = prepared_static_entry_contract_for_source(&machine, prepared_static_source, 64);
    machine.record_prepared_static_entry_runtime_success_for_entry_contract(&entry_contract, 7);
    assert!(
        super::prepared_static_instruction_execution_source_for_current_execution_without_recording_lookup(&mut machine)
            .unwrap()
            .is_some()
    );
}

#[test]
fn prepared_control_entry_diagnostic_decline_does_not_suppress_future_entry_selection() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xE000u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(true);
    let payload_imports = machine.build_static_arm7tdmi_prepared_payload_imports(
        &[],
        &[],
        &[
            GbaMachineArm7tdmiPreparedControlEntryImport::new_terminal_branch(
                ENTRY_ADDRESS,
                ArmExecutionMode::Thumb,
                1,
                EffectGraphPreparedExitContract::unconditional_branch(u64::from(ENTRY_ADDRESS), 0xE000, u64::from(ENTRY_ADDRESS + 4)),
            ),
        ],
    );
    machine.import_static_arm7tdmi_prepared_payloads(&payload_imports);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);

    for _ in 0..8 {
        let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
        assert!(
            execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 16)
                .unwrap()
                .is_none()
        );
    }

    assert!(
        super::prepared_static_instruction_execution_source_for_current_execution_without_recording_lookup(&mut machine)
            .unwrap()
            .is_some()
    );
}

#[test]
fn prepared_static_min_cycle_budget_uses_runtime_feedback_floor() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x1C00u16.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .stage_and_import_arm7tdmi_rom_block_cache_for_execution_candidate(GbaMachineArm7tdmiRomBlockWarmupCandidate::new(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            3,
        ))
        .unwrap();
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        3,
    )]);
    let prepared_static_source = prepared_static_block_entry_source_for_execution_address(&machine, ENTRY_ADDRESS, ArmExecutionMode::Thumb);

    assert_eq!(super::prepared_static_min_cycle_budget(&machine, prepared_static_source), 3);

    let entry_contract = prepared_static_entry_contract_for_source(&machine, prepared_static_source, 64);
    machine.record_prepared_static_entry_runtime_success_for_entry_contract(&entry_contract, 18);
    assert_eq!(super::prepared_static_min_cycle_budget(&machine, prepared_static_source), 18);

    machine.record_prepared_static_entry_runtime_cycle_floor_for_entry_contract(&entry_contract, 25);
    assert_eq!(super::prepared_static_min_cycle_budget(&machine, prepared_static_source), 25);
}

#[test]
fn prepared_control_terminal_branch_min_cycle_budget_uses_dynamic_exit_floor() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xD1FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    let payload_imports = machine.build_static_arm7tdmi_prepared_payload_imports(
        &[],
        &[],
        &[
            GbaMachineArm7tdmiPreparedControlEntryImport::new_terminal_branch(
                ENTRY_ADDRESS,
                ArmExecutionMode::Thumb,
                1,
                EffectGraphPreparedExitContract::conditional_branch(
                    u64::from(ENTRY_ADDRESS),
                    0xD1FE,
                    u64::from(ENTRY_ADDRESS + 6),
                    u64::from(ENTRY_ADDRESS + 4),
                ),
            ),
        ],
    );
    machine.import_static_arm7tdmi_prepared_payloads(&payload_imports);

    let prepared_static_source = prepared_static_block_entry_source_for_execution_address(&machine, ENTRY_ADDRESS, ArmExecutionMode::Thumb);

    assert!(super::prepared_static_min_cycle_budget(&machine, prepared_static_source) > 9);
}

#[test]
fn prepared_direct_memory_poll_branch_min_cycle_budget_uses_read_entry_floor() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x29A1u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::direct_read(3, 0, 2, 0),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 4),
                0xD1FC,
                u64::from(ENTRY_ADDRESS + 10),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);

    let prepared_static_source = prepared_static_block_entry_source_for_execution_address(&machine, ENTRY_ADDRESS, ArmExecutionMode::Thumb);

    assert_eq!(super::prepared_static_min_cycle_budget(&machine, prepared_static_source), 12);
}

#[test]
fn prepared_direct_memory_poll_loop_min_cycle_budget_uses_continuation_floor() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x28A1u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    let register_payload = GbaMachineArm7tdmiPreparedRegisterEffectPayload::from_ops(&[GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbDataProcessing(
        ThumbDataProcessingEffect::CompareImmediate {
            register_index: 0,
            immediate: 0xA1,
        },
    )]);
    let payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(
        Vec::new(),
        vec![GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
                ENTRY_ADDRESS,
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
                2,
                EffectGraphMemoryEffectLayout::direct_read(3, 0, 2, 0),
                EffectGraphPreparedExitContract::conditional_branch(
                    u64::from(ENTRY_ADDRESS + 4),
                    0xD1FC,
                    u64::from(ENTRY_ADDRESS + 10),
                    u64::from(ENTRY_ADDRESS + 4),
                ),
            ),
            GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(2, 1, register_payload, false),
        )],
    );
    machine.import_static_arm7tdmi_prepared_payloads(&payload_imports);

    let prepared_static_source = prepared_static_block_entry_source_for_execution_address(&machine, ENTRY_ADDRESS, ArmExecutionMode::Thumb);

    assert_eq!(super::prepared_static_min_cycle_budget(&machine, prepared_static_source), 32);
    assert!(super::prepared_static_min_cycle_budget_for_span_member_within_cycle_budget(&machine, prepared_static_source.entry_member(), 31).is_none());
}

#[test]
fn prepared_static_runtime_feedback_pages_are_lazy_until_runtime_feedback_is_recorded() {
    const REGISTER_ENTRY_ADDRESS: u32 = 0x0800_0000;
    const MEMORY_ENTRY_ADDRESS: u32 = 0x0800_1000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x1C00u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        REGISTER_ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        3,
    )]);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            MEMORY_ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_read(2, 1, 4, 4),
        ),
    ]);

    let register_source = prepared_static_block_entry_source_for_execution_address(&machine, REGISTER_ENTRY_ADDRESS, ArmExecutionMode::Thumb);
    let memory_source = prepared_static_block_entry_source_for_execution_address(&machine, MEMORY_ENTRY_ADDRESS, ArmExecutionMode::Thumb);
    assert!(!machine.prepared_static_runtime_feedback_pages_are_materialized_for_source(register_source));
    assert!(!machine.prepared_static_runtime_feedback_pages_are_materialized_for_source(memory_source));

    machine.record_prepared_static_entry_runtime_reject_for_source(register_source, 64);
    let register_contract = prepared_static_entry_contract_for_source(&machine, register_source, 64);
    machine.record_prepared_static_entry_runtime_success_for_entry_contract(&register_contract, 7);
    machine.record_prepared_static_entry_runtime_cycle_floor_for_entry_contract(&register_contract, 9);

    machine.record_prepared_static_entry_runtime_reject_for_source(memory_source, 64);
    let memory_contract = prepared_static_entry_contract_for_source(&machine, memory_source, 64);
    machine.record_prepared_static_entry_runtime_success_for_entry_contract(&memory_contract, 7);
    machine.record_prepared_static_entry_runtime_cycle_floor_for_entry_contract(&memory_contract, 9);

    assert!(machine.prepared_static_runtime_feedback_pages_are_materialized_for_source(register_source));
    assert!(machine.prepared_static_runtime_feedback_pages_are_materialized_for_source(memory_source));
}

#[test]
fn prepared_direct_memory_cycle_budget_reject_records_runtime_cycle_floor() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0800_1000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6851u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x3101u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_read(2, 1, 4, 4),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, LOAD_BASE_ADDRESS))
        .unwrap();
    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let initial_min_cycle_budget = super::prepared_static_min_cycle_budget(&machine, prepared_static_source);
    assert!(initial_min_cycle_budget > 2);

    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, initial_min_cycle_budget - 1).unwrap();

    assert!(prepared_run_step.is_none());
    assert_eq!(
        super::prepared_static_min_cycle_budget(&machine, prepared_static_source),
        initial_min_cycle_budget
    );
}

#[test]
fn prepared_block_memory_source_uses_execution_block_payload_after_pc_payload_lookup_is_stale() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6851u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_read(2, 1, 4, 4),
            EffectGraphPreparedExitContract::static_fallthrough(u64::from(ENTRY_ADDRESS + 6)),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    let initial_prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let initial_min_cycle_budget = super::prepared_static_min_cycle_budget(&machine, initial_prepared_static_source);

    machine.clear_static_prepared_memory_payload_lookup_for_test(ArmExecutionMode::Thumb);

    let instruction_source = super::prepared_static_instruction_execution_source_for_current_execution_without_recording_lookup(&mut machine)
        .unwrap()
        .unwrap();
    assert!(matches!(
        instruction_source,
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(_)
    ));
    let prepared_static_source = instruction_source
        .prepared_static_block_entry_source()
        .expect("expected prepared static source after clearing stale payload lookup");
    assert_eq!(
        super::prepared_static_min_cycle_budget(&machine, prepared_static_source),
        initial_min_cycle_budget
    );
}

#[test]
fn prepared_block_memory_import_rejects_inconsistent_static_fallthrough_contract() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6851u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_read(2, 1, 4, 4),
            EffectGraphPreparedExitContract::static_fallthrough(u64::from(ENTRY_ADDRESS + 4)),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);

    let prepared_entry = machine.prepared_memory_entry_for_execution_address(ENTRY_ADDRESS, ArmExecutionMode::Thumb);
    assert_eq!(prepared_entry.op_count(), 0);
    assert!(
        super::prepared_static_instruction_execution_source_for_current_execution_without_recording_lookup(&mut machine)
            .unwrap()
            .is_none()
    );
}

#[test]
fn prepared_direct_memory_min_cycle_budget_uses_register_prefix_first_op_floor() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x6851u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    let register_payload = GbaMachineArm7tdmiPreparedRegisterEffectPayload::from_ops(&[
        GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbAddressOperation(ThumbAddressOperationEffect::AddToRegister {
            destination_register_index: 2,
            base_register_index: 2,
            immediate_offset: 4,
        }),
    ]);
    let payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(
        Vec::new(),
        vec![GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
                ENTRY_ADDRESS,
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
                2,
                EffectGraphMemoryEffectLayout::direct_read(2, 1, 4, 4),
            ),
            GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(2, 1 << 1, register_payload, false),
        )],
    );
    machine.import_static_arm7tdmi_prepared_payloads(&payload_imports);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);

    assert!(super::prepared_static_min_cycle_budget(&machine, prepared_static_source) > 3);
}

#[test]
fn prepared_direct_memory_opcode_direct_first_memory_op_min_cycle_budget_uses_decoded_floor() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0800_1000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6851u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x3101u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    let register_payload = GbaMachineArm7tdmiPreparedRegisterEffectPayload::from_ops(&[
        GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbAddressOperation(ThumbAddressOperationEffect::AddToRegister {
            destination_register_index: 1,
            base_register_index: 1,
            immediate_offset: 1,
        }),
    ]);
    let payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(
        Vec::new(),
        vec![GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_kind(
                ENTRY_ADDRESS,
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
                2,
            ),
            GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(2, 1, register_payload, false),
        )],
    );
    machine.import_static_arm7tdmi_prepared_payloads(&payload_imports);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, LOAD_BASE_ADDRESS))
        .unwrap();
    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);

    assert!(super::prepared_static_min_cycle_budget(&machine, prepared_static_source) > 2);
}

#[test]
fn prepared_effect_block_source_executes_and_advances_pc() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[8..10].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .stage_and_import_arm7tdmi_rom_block_cache_for_execution_candidate(GbaMachineArm7tdmiRomBlockWarmupCandidate::new(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            4,
        ))
        .unwrap();
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        4,
    )]);
    machine.clear_active_arm7tdmi_block_cursor();
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();
    let prepared_static_source = instruction_source
        .prepared_static_block_entry_source()
        .expect("expected PC-keyed prepared effect block source");
    let span_run_contract = super::prepared_static_execution_block_span_run_contract_for_source(
        &machine,
        prepared_static_source,
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(64),
    )
    .expect("expected prepared register-only span contract");
    let prepared_run_step = super::execute_prepared_static_execution_block_span_run(&mut machine, span_run_contract)
        .unwrap()
        .expect("expected prepared register-only run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 4);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 12
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_lookup_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_hit_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 4);
    assert_eq!(counters.prepared_effect_block_entry_execution_max_instruction_count(), 4);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_register_payload_executes_single_thumb_address_operation() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STACK_POINTER_VALUE: u32 = 0x0300_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xB003u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        1,
    )]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, STACK_POINTER_VALUE))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    assert_eq!(prepared_static_source.op_count(), 1);
    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 64)
        .unwrap()
        .expect("expected prepared register payload run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_prepared_register_payload_execution_count(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        STACK_POINTER_VALUE + 12
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 6
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn foreground_rejects_single_register_prepared_singleton_to_scalar() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STACK_POINTER_VALUE: u32 = 0x0300_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xB003u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        1,
    )]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, STACK_POINTER_VALUE))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    machine.step(64).unwrap();

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        STACK_POINTER_VALUE + 12
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 0);
    assert_eq!(
        counters.prepared_effect_block_entry_execution_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload.index()],
        0
    );
}

#[test]
fn foreground_rejects_short_register_prepared_span_to_scalar() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STACK_POINTER_VALUE: u32 = 0x0300_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xB003u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xB003u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xB003u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 1),
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new(ENTRY_ADDRESS + 2, ArmExecutionMode::Thumb, 1),
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new(ENTRY_ADDRESS + 4, ArmExecutionMode::Thumb, 1),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, STACK_POINTER_VALUE))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    machine.step(64).unwrap();

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        STACK_POINTER_VALUE + 36
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 0);
    assert_eq!(
        counters.prepared_effect_block_entry_execution_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload.index()],
        0
    );
}

#[test]
fn prepared_register_payload_executes_single_thumb_data_processing_operation() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x21ABu16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        1,
    )]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    assert_eq!(prepared_static_source.op_count(), 1);
    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 64)
        .unwrap()
        .expect("expected prepared register payload run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_prepared_register_payload_execution_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0xAB);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 6
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_register_payload_declines_without_mutating_when_cycle_budget_is_too_small() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x21ABu16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        1,
    )]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    let initial_r1 = machine.arm7tdmi_register_file().read_register(1).unwrap();
    let initial_pc = machine
        .arm7tdmi_register_file()
        .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 1).unwrap();

    assert!(prepared_run_step.is_none());
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), initial_r1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        initial_pc
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 1);
    assert_eq!(
        counters.prepared_effect_block_entry_fallback_reason_counts()[GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::CycleBudget.counter_index()],
        1
    );
    assert_eq!(
        counters.prepared_effect_block_entry_fallback_reason_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::CycleBudget.counter_index()]
            [GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload.index()],
        1
    );
    let prepared_static_source = prepared_static_block_entry_source_for_execution_address(&machine, ENTRY_ADDRESS, ArmExecutionMode::Thumb);
    assert!(super::prepared_static_min_cycle_budget(&machine, prepared_static_source) > 1);
}

#[test]
fn prepared_register_payload_executes_thumb_call_setup_prefix_static_fallthrough() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STACK_POINTER_VALUE: u32 = 0x0300_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x4668u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C21u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xF000u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new_with_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            2,
            EffectGraphPreparedExitContract::static_fallthrough(u64::from(ENTRY_ADDRESS + 8)),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, STACK_POINTER_VALUE)?;
            register_file.write_register(4, 0x1234_5678)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 64)
        .unwrap()
        .expect("expected prepared register call setup prefix run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), STACK_POINTER_VALUE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x1234_5678);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 8
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_register_payload_executes_multi_op_thumb_data_processing_block() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x21ABu16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x3102u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        2,
    )]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    assert_eq!(prepared_static_source.op_count(), 2);
    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 64)
        .unwrap()
        .expect("expected multi-op prepared register payload run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(machine.arm7tdmi_prepared_register_payload_execution_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0xAD);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 8
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(
        counters.prepared_effect_block_entry_execution_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload.index()],
        1
    );
    assert_eq!(
        counters.prepared_effect_block_entry_execution_class_instruction_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload.index()],
        2
    );
    assert_eq!(
        counters.prepared_effect_block_entry_execution_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::CachedFallback.index()],
        0
    );
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_register_payload_commits_prefix_when_later_op_exceeds_budget() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;

    fn build_machine() -> GbaMachine {
        let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
        rom_bytes[0..2].copy_from_slice(&0x21ABu16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x3102u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
        let mut machine = GbaMachine::new().unwrap();
        machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        machine.set_execution_diagnostics_enabled(false);
        machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            2,
        )]);
        initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
        machine.set_arm7tdmi_performance_counters_enabled(true);
        machine.reset_arm7tdmi_performance_counters();
        machine
    }

    let mut full_budget_machine = build_machine();
    let full_budget_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut full_budget_machine);
    let full_budget_run_step = execute_prepared_static_span_run_for_source(&mut full_budget_machine, full_budget_static_source, 64)
        .unwrap()
        .expect("expected full-budget prepared register payload run to execute");
    assert_eq!(full_budget_run_step.executed_instruction_count(), 2);

    let mut prefix_run = None;
    for cycle_budget in 1..full_budget_run_step.cycle_count() {
        let mut prefix_budget_machine = build_machine();
        let prefix_budget_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut prefix_budget_machine);
        let Some(prefix_run_step) = execute_prepared_static_span_run_for_source(&mut prefix_budget_machine, prefix_budget_static_source, cycle_budget).unwrap()
        else {
            continue;
        };
        if prefix_run_step.executed_instruction_count() == 1 {
            prefix_run = Some((prefix_budget_machine, prefix_run_step));
            break;
        }
    }

    let (prefix_budget_machine, prefix_run_step) = prefix_run.expect("expected a budget that commits one prepared register op");
    assert_ne!(prefix_run_step.cycle_count(), 0);
    assert_eq!(prefix_budget_machine.arm7tdmi_prepared_register_payload_execution_count(), 1);
    assert_eq!(
        prefix_budget_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xAB
    );
    assert_eq!(
        prefix_budget_machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 6
    );
    let counters = prefix_budget_machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_register_payload_executes_terminal_thumb_conditional_branch_exit() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x2101u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x2900u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new_with_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            2,
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 4),
                0xD1FC,
                u64::from(ENTRY_ADDRESS + 10),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 64)
        .unwrap()
        .expect("expected prepared register branch run to execute");

    assert!(prepared_run_step.executed_instruction_count() > 3);
    assert_eq!(prepared_run_step.executed_instruction_count() % 3, 0);
    assert_eq!(machine.arm7tdmi_prepared_register_payload_execution_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 4
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(
        counters.prepared_effect_block_entry_execution_instruction_count(),
        prepared_run_step.executed_instruction_count() as u64
    );
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_control_payload_executes_thumb_terminal_branch_entry() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const TARGET_INSTRUCTION_ADDRESS: u32 = 0x0800_0008;
    const TARGET_PROGRAM_COUNTER: u32 = TARGET_INSTRUCTION_ADDRESS + 4;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xE002u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    let payload_imports = machine.build_static_arm7tdmi_prepared_payload_imports(
        &[],
        &[],
        &[
            GbaMachineArm7tdmiPreparedControlEntryImport::new_terminal_branch(
                ENTRY_ADDRESS,
                ArmExecutionMode::Thumb,
                1,
                EffectGraphPreparedExitContract::unconditional_branch(u64::from(ENTRY_ADDRESS), 0xE002, u64::from(TARGET_PROGRAM_COUNTER)),
            ),
        ],
    );
    machine.import_static_arm7tdmi_prepared_payloads(&payload_imports);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 64)
        .unwrap()
        .expect("expected prepared control branch run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        TARGET_PROGRAM_COUNTER
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(
        counters.prepared_effect_block_entry_execution_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::Unknown.index()],
        1
    );
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_control_payload_executes_arm_terminal_branch_entry() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const TARGET_INSTRUCTION_ADDRESS: u32 = 0x0800_0010;
    const TARGET_PROGRAM_COUNTER: u32 = TARGET_INSTRUCTION_ADDRESS + 8;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..4].copy_from_slice(&0xEA00_0002u32.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    let payload_imports = machine.build_static_arm7tdmi_prepared_payload_imports(
        &[],
        &[],
        &[
            GbaMachineArm7tdmiPreparedControlEntryImport::new_terminal_branch(
                ENTRY_ADDRESS,
                ArmExecutionMode::Arm,
                1,
                EffectGraphPreparedExitContract::unconditional_branch(u64::from(ENTRY_ADDRESS), 0xEA00_0002, u64::from(TARGET_PROGRAM_COUNTER)),
            ),
        ],
    );
    machine.import_static_arm7tdmi_prepared_payloads(&payload_imports);
    initialize_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 64)
        .unwrap()
        .expect("expected prepared ARM control branch run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        TARGET_PROGRAM_COUNTER
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_register_payload_commits_prefix_when_terminal_thumb_branch_exceeds_budget() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;

    fn prepared_terminal_branch_machine() -> GbaMachine {
        let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
        rom_bytes[0..2].copy_from_slice(&0x2101u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x2900u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
        let mut machine = GbaMachine::new().unwrap();
        machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        machine.set_execution_diagnostics_enabled(false);
        machine.import_static_arm7tdmi_prepared_register_entries(&[
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new_with_exit_contract(
                ENTRY_ADDRESS,
                ArmExecutionMode::Thumb,
                2,
                EffectGraphPreparedExitContract::conditional_branch(
                    u64::from(ENTRY_ADDRESS + 4),
                    0xD1FC,
                    u64::from(ENTRY_ADDRESS + 10),
                    u64::from(ENTRY_ADDRESS + 4),
                ),
            ),
        ]);
        initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
        machine.set_arm7tdmi_performance_counters_enabled(true);
        machine.reset_arm7tdmi_performance_counters();
        machine
    }

    let mut full_budget_machine = prepared_terminal_branch_machine();
    let full_budget_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut full_budget_machine);
    let full_budget_run_step = execute_prepared_static_span_run_for_source(&mut full_budget_machine, full_budget_static_source, 64)
        .unwrap()
        .expect("expected full prepared register branch run to execute");
    assert!(full_budget_run_step.executed_instruction_count() > 3);
    assert_eq!(full_budget_run_step.executed_instruction_count() % 3, 0);

    let mut prefix_run = None;
    for cycle_budget in 1..full_budget_run_step.cycle_count() {
        let mut prefix_budget_machine = prepared_terminal_branch_machine();
        let prefix_budget_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut prefix_budget_machine);
        let Some(prefix_budget_run_step) =
            execute_prepared_static_span_run_for_source(&mut prefix_budget_machine, prefix_budget_static_source, cycle_budget).unwrap()
        else {
            continue;
        };
        if prefix_budget_run_step.executed_instruction_count() == 2 {
            prefix_run = Some((prefix_budget_machine, prefix_budget_run_step));
            break;
        }
    }

    let (prefix_budget_machine, prefix_budget_run_step) = prefix_run.expect("expected a budget that commits the register prefix before the branch");
    assert_ne!(prefix_budget_run_step.cycle_count(), 0);
    assert_eq!(prefix_budget_machine.arm7tdmi_prepared_register_payload_execution_count(), 1);
    assert_eq!(
        prefix_budget_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        1
    );
    assert_eq!(
        prefix_budget_machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 8
    );
    let counters = prefix_budget_machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_register_payload_executes_hot_thumb_register_suffix_terminal_branch() {
    const BRANCH_TARGET_ADDRESS: u32 = 0x0800_0000;
    const ENTRY_ADDRESS: u32 = BRANCH_TARGET_ADDRESS + 6;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[6..8].copy_from_slice(&0x0C09u16.to_le_bytes());
    rom_bytes[8..10].copy_from_slice(&0x4301u16.to_le_bytes());
    rom_bytes[10..12].copy_from_slice(&0x3202u16.to_le_bytes());
    rom_bytes[12..14].copy_from_slice(&0x1C58u16.to_le_bytes());
    rom_bytes[14..16].copy_from_slice(&0x0600u16.to_le_bytes());
    rom_bytes[16..18].copy_from_slice(&0x0E03u16.to_le_bytes());
    rom_bytes[18..20].copy_from_slice(&0x2B0Fu16.to_le_bytes());
    rom_bytes[20..22].copy_from_slice(&0xD9F4u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new_with_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            7,
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 14),
                0xD9F4,
                u64::from(ENTRY_ADDRESS + 20),
                u64::from(BRANCH_TARGET_ADDRESS + 4),
            ),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x1234)?;
            register_file.write_register(1, 0xABCD_0000)?;
            register_file.write_register(2, 8)?;
            register_file.write_register(3, 3)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    assert_eq!(prepared_static_source.op_count(), 7);
    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 512)
        .unwrap()
        .expect("expected hot prepared register suffix run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 8);
    assert_eq!(machine.arm7tdmi_prepared_register_payload_execution_count(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        BRANCH_TARGET_ADDRESS + 4
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 8);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_register_payload_executes_terminal_thumb_unconditional_branch_exit() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x2101u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x2900u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FCu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new_with_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            2,
            EffectGraphPreparedExitContract::unconditional_branch(u64::from(ENTRY_ADDRESS + 4), 0xE7FC, u64::from(ENTRY_ADDRESS + 4)),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 64)
        .unwrap()
        .expect("expected prepared register unconditional branch run to execute");

    assert!(prepared_run_step.executed_instruction_count() > 3);
    assert_eq!(prepared_run_step.executed_instruction_count() % 3, 0);
    assert_eq!(machine.arm7tdmi_prepared_register_payload_execution_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 4
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(
        counters.prepared_effect_block_entry_execution_instruction_count(),
        prepared_run_step.executed_instruction_count() as u64
    );
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_register_payload_executes_arm_data_processing_block() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const ARM_MOV_R1_IMMEDIATE_ONE_OPCODE: u32 = 0xE3A0_1001;
    const ARM_ADD_R1_R1_IMMEDIATE_TWO_OPCODE: u32 = 0xE281_1002;
    const ARM_SOFTWARE_INTERRUPT_OPCODE: u32 = 0xEF00_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..4].copy_from_slice(&ARM_MOV_R1_IMMEDIATE_ONE_OPCODE.to_le_bytes());
    rom_bytes[4..8].copy_from_slice(&ARM_ADD_R1_R1_IMMEDIATE_TWO_OPCODE.to_le_bytes());
    rom_bytes[8..12].copy_from_slice(&ARM_SOFTWARE_INTERRUPT_OPCODE.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Arm,
        2,
    )]);
    initialize_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    assert_eq!(prepared_static_source.op_count(), 2);
    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 64)
        .unwrap()
        .expect("expected prepared ARM register payload run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(machine.arm7tdmi_prepared_register_payload_execution_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 3);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 16
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_register_payload_executes_terminal_arm_unconditional_branch_exit() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const ARM_MOV_R1_IMMEDIATE_ONE_OPCODE: u32 = 0xE3A0_1001;
    const ARM_BRANCH_TO_ENTRY_OPCODE: u32 = 0xEAFF_FFFD;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..4].copy_from_slice(&ARM_MOV_R1_IMMEDIATE_ONE_OPCODE.to_le_bytes());
    rom_bytes[4..8].copy_from_slice(&ARM_BRANCH_TO_ENTRY_OPCODE.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new_with_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Arm,
            1,
            EffectGraphPreparedExitContract::unconditional_branch(u64::from(ENTRY_ADDRESS + 4), ARM_BRANCH_TO_ENTRY_OPCODE, u64::from(ENTRY_ADDRESS + 8)),
        ),
    ]);
    initialize_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 64)
        .unwrap()
        .expect("expected prepared ARM register branch run to execute");

    assert!(prepared_run_step.executed_instruction_count() > 2);
    assert_eq!(prepared_run_step.executed_instruction_count() % 2, 0);
    assert_eq!(machine.arm7tdmi_prepared_register_payload_execution_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 8
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(
        counters.prepared_effect_block_entry_execution_instruction_count(),
        prepared_run_step.executed_instruction_count() as u64
    );
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_register_import_skips_unsupported_payload() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const ARM_SOFTWARE_INTERRUPT_OPCODE: u32 = 0xEF00_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..4].copy_from_slice(&ARM_SOFTWARE_INTERRUPT_OPCODE.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Arm,
        1,
    )]);
    initialize_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();

    assert!(!matches!(
        instruction_source,
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(_)
    ));
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_hit_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_import_skips_unsupported_layout_only_entry() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6811u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::copy(2, 3, 1, 4, 1, 0, 0),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();

    assert!(!matches!(
        instruction_source,
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(_)
    ));
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_hit_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn unsupported_prepared_direct_memory_runtime_reject_suppresses_future_entry_selection() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x7801u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_kind(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
        1,
    )]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(0, GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_VCOUNT_OFFSET)))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 64).unwrap();

    assert!(prepared_run_step.is_none());
    assert_eq!(
        machine
            .arm7tdmi_performance_counters()
            .prepared_effect_block_entry_fallback_count(),
        1
    );
    assert_eq!(
        machine
            .arm7tdmi_performance_counters()
            .prepared_effect_block_entry_fallback_reason_counts()[GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::RuntimeGuard.counter_index()],
        1
    );
    assert_eq!(
        machine
            .arm7tdmi_performance_counters()
            .prepared_direct_memory_runtime_guard_reason_counts()[GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::LoadSurfaceRuntimeEventful.index()],
        1
    );
    assert_eq!(
        machine
            .arm7tdmi_performance_counters()
            .prepared_direct_memory_runtime_guard_reason_region_counts()
            [GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::LoadSurfaceRuntimeEventful.index()][4],
        1
    );
    assert!(
        super::prepared_static_instruction_execution_source_for_current_execution_without_recording_lookup(&mut machine)
            .unwrap()
            .is_none()
    );
}

#[test]
fn prepared_dense_memory_import_skips_entry_without_layout_or_bulk_plan() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6011u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x6051u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_dense_memory(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 2),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();

    assert!(!matches!(
        instruction_source,
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(_)
    ));
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_hit_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_block_memory_entry_source_executes_and_advances_pc() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xC306u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind(EffectGraphMemoryEffectKind::BlockWrite, 3, (1u16 << 1) | (1u16 << 2), 1 | (2 << 4), 4, 2),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, 0x1122_3344)?;
            register_file.write_register(2, 0x5566_7788)?;
            register_file.write_register(3, STORE_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();
    let prepared_static_source = instruction_source
        .prepared_static_block_entry_source()
        .expect("expected PC-keyed prepared block-memory source");
    let run_contract = super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::from_prepared_static_source_after_entry_source_guard(
        &mut machine,
        prepared_static_source,
        ArenaHandle::dummy(),
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(64),
    )
    .expect("expected prepared block-memory entry run contract");
    assert!(matches!(
        run_contract,
        super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::BlockMemoryEntry(_)
    ));
    let prepared_run_step = super::execute_prepared_static_foreground_execution_block_run_after_entry_source_guard(&mut machine, &run_contract)
        .unwrap()
        .expect("expected prepared block-memory entry run to execute")
        .into_active_block_tail_run_step();

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(read_word(&machine, STORE_ADDRESS), 0x1122_3344);
    assert_eq!(read_word(&machine, STORE_ADDRESS + 4), 0x5566_7788);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), STORE_ADDRESS + 8);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 6
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_lookup_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_hit_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_control_entry_source_executes_terminal_thumb_branch_without_span_member_dispatch() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    let control_entries = [
        GbaMachineArm7tdmiPreparedControlEntryImport::new_terminal_branch(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            1,
            EffectGraphPreparedExitContract::unconditional_branch(u64::from(ENTRY_ADDRESS), 0xE7FE, u64::from(ENTRY_ADDRESS + 4)),
        ),
    ];
    let payload_imports = machine.build_static_arm7tdmi_prepared_payload_imports(&[], &[], &control_entries);
    machine.import_static_arm7tdmi_prepared_payloads(&payload_imports);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();
    let prepared_static_source = instruction_source
        .prepared_static_block_entry_source()
        .expect("expected PC-keyed prepared control source");
    let run_contract = super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::from_prepared_static_source_after_entry_source_guard(
        &mut machine,
        prepared_static_source,
        ArenaHandle::dummy(),
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(64),
    )
    .expect("expected prepared control entry run contract");
    assert!(matches!(
        run_contract,
        super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::ControlEntry(_)
    ));
    let super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::ControlEntry(control_run_contract) = &run_contract else {
        panic!("expected prepared control entry run contract");
    };
    assert!(control_run_contract.has_cached_payload_handle());
    assert!(!control_run_contract.has_uncached_inline_payload());
    let prepared_run_step = super::execute_prepared_static_foreground_execution_block_run_after_entry_source_guard(&mut machine, &run_contract)
        .unwrap()
        .expect("expected prepared control entry run to execute")
        .into_active_block_tail_run_step();

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 4
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_instruction_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_block_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_block_memory_foreground_entry_fuses_fallthrough_successor() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xC306u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xC306u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let block_memory_layout =
        EffectGraphMemoryEffectLayout::block_memory_with_kind(EffectGraphMemoryEffectKind::BlockWrite, 3, (1u16 << 1) | (1u16 << 2), 1 | (2 << 4), 4, 2);
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            block_memory_layout,
        ),
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS + 2,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            block_memory_layout,
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, 0x1122_3344)?;
            register_file.write_register(2, 0x5566_7788)?;
            register_file.write_register(3, STORE_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let run_contract = super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::from_prepared_static_source_after_entry_source_guard(
        &mut machine,
        prepared_static_source,
        ArenaHandle::dummy(),
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(128),
    )
    .expect("expected prepared block-memory entry run contract");
    let super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::BlockMemoryEntry(block_memory_run_contract) = &run_contract else {
        panic!("expected prepared BlockMemory entry run contract");
    };
    assert!(block_memory_run_contract.uses_thumb_store_multiple_chain_route());
    assert!(block_memory_run_contract.uses_thumb_store_multiple_direct_safe_chain_route());

    let prepared_run_step = super::execute_prepared_static_foreground_execution_block_run_after_entry_source_guard(&mut machine, &run_contract)
        .unwrap()
        .expect("expected prepared block-memory foreground chain to execute")
        .into_active_block_tail_run_step();

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(read_word(&machine, STORE_ADDRESS), 0x1122_3344);
    assert_eq!(read_word(&machine, STORE_ADDRESS + 4), 0x5566_7788);
    assert_eq!(read_word(&machine, STORE_ADDRESS + 8), 0x1122_3344);
    assert_eq!(read_word(&machine, STORE_ADDRESS + 12), 0x5566_7788);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), STORE_ADDRESS + 16);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_byte_count(), 16);
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_block_count(), 2);
}

#[test]
fn prepared_block_memory_direct_safe_chain_rejects_stale_entry_source_after_guard() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STALE_ADDRESS: u32 = 0x0800_0004;
    const STORE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xC306u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xC306u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let block_memory_layout =
        EffectGraphMemoryEffectLayout::block_memory_with_kind(EffectGraphMemoryEffectKind::BlockWrite, 3, (1u16 << 1) | (1u16 << 2), 1 | (2 << 4), 4, 2);
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            block_memory_layout,
        ),
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS + 2,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            block_memory_layout,
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, 0x1122_3344)?;
            register_file.write_register(2, 0x5566_7788)?;
            register_file.write_register(3, STORE_ADDRESS)
        })
        .unwrap();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let run_contract = super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::from_prepared_static_source_after_entry_source_guard(
        &mut machine,
        prepared_static_source,
        ArenaHandle::dummy(),
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(128),
    )
    .expect("expected prepared block-memory entry run contract");
    let super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::BlockMemoryEntry(block_memory_run_contract) = &run_contract else {
        panic!("expected prepared BlockMemory entry run contract");
    };
    assert!(block_memory_run_contract.uses_thumb_store_multiple_direct_safe_chain_route());

    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, STALE_ADDRESS);
    let prepared_run_step = super::execute_prepared_static_foreground_execution_block_run_after_entry_source_guard(&mut machine, &run_contract).unwrap();

    assert!(prepared_run_step.is_none());
    assert_eq!(read_word(&machine, STORE_ADDRESS), 0);
    assert_eq!(read_word(&machine, STORE_ADDRESS + 4), 0);
}

#[test]
fn prepared_block_memory_foreground_entry_packs_thumb_push_fallthrough_successor() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STACK_END_ADDRESS: u32 = 0x0200_2010;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xB510u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xB420u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
                EffectGraphMemoryEffectKind::BlockWrite,
                ARM_STACK_POINTER_REGISTER_INDEX as u8,
                (1u16 << 4) | (1u16 << ARM_LINK_REGISTER_INDEX),
                4 | (u64::from(ARM_LINK_REGISTER_INDEX as u8) << 4),
                4,
                2,
                false,
                true,
                true,
            ),
        ),
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS + 2,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
                EffectGraphMemoryEffectKind::BlockWrite,
                ARM_STACK_POINTER_REGISTER_INDEX as u8,
                1u16 << 5,
                5,
                4,
                1,
                false,
                true,
                true,
            ),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(4, 0x1122_3344)?;
            register_file.write_register(5, 0x99AA_BBCC)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, 0x5566_7788)?;
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, STACK_END_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let run_contract = super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::from_prepared_static_source_after_entry_source_guard(
        &mut machine,
        prepared_static_source,
        ArenaHandle::dummy(),
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(128),
    )
    .expect("expected prepared block-memory entry run contract");
    let super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::BlockMemoryEntry(block_memory_run_contract) = &run_contract else {
        panic!("expected prepared BlockMemory entry run contract");
    };
    assert!(block_memory_run_contract.uses_thumb_store_multiple_direct_safe_chain_route());

    let prepared_run_step = super::execute_prepared_static_foreground_execution_block_run_after_entry_source_guard(&mut machine, &run_contract)
        .unwrap()
        .expect("expected prepared push foreground chain to execute")
        .into_active_block_tail_run_step();

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(read_word(&machine, STACK_END_ADDRESS - 12), 0x99AA_BBCC);
    assert_eq!(read_word(&machine, STACK_END_ADDRESS - 8), 0x1122_3344);
    assert_eq!(read_word(&machine, STACK_END_ADDRESS - 4), 0x5566_7788);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        STACK_END_ADDRESS - 12
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_byte_count(), 12);
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_block_count(), 2);
}

#[test]
fn prepared_block_memory_entry_accepts_single_memory_effects() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6051u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x6093u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_kind(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
        2,
    )]);
    machine.set_execution_diagnostics_enabled(false);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, 0x1122_3344)?;
            register_file.write_register(2, STORE_ADDRESS)?;
            register_file.write_register(3, 0x5566_7788)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 64)
        .unwrap()
        .expect("expected prepared memory-effect run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(read_word(&machine, STORE_ADDRESS + 4), 0x1122_3344);
    assert_eq!(read_word(&machine, STORE_ADDRESS + 8), 0x5566_7788);
    assert_eq!(
        machine
            .arm7tdmi_performance_counters()
            .prepared_effect_block_entry_fallback_count(),
        0
    );
}

#[test]
fn prepared_direct_memory_entry_executes_imported_thumb_load_layout() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6851u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_read(2, 1, 4, 4),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_word(&mut machine, LOAD_BASE_ADDRESS + 4, 0x2468_ACE0);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, LOAD_BASE_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 64)
        .unwrap()
        .expect("expected prepared direct-memory run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x2468_ACE0);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 6
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_rotates_unaligned_thumb_word_load() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6851u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_read(2, 1, 4, 4),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_word(&mut machine, LOAD_BASE_ADDRESS + 4, 0x1122_3344);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, LOAD_BASE_ADDRESS + 1))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared unaligned word load to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x4411_2233);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
    assert_eq!(
        counters.prepared_direct_memory_runtime_guard_reason_counts()[GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::UnalignedAddress.index()],
        0
    );
}

#[test]
fn prepared_direct_memory_entry_rotates_unaligned_thumb_halfword_load() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x89D1u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_read(2, 1, 2, 14),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_halfword(&mut machine, LOAD_BASE_ADDRESS + 14, 0x1234);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, LOAD_BASE_ADDRESS + 1))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared unaligned halfword load to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x3400_0012);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
    assert_eq!(
        counters.prepared_direct_memory_runtime_guard_reason_counts()[GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::UnalignedAddress.index()],
        0
    );
}

#[test]
fn prepared_direct_memory_entry_executes_unaligned_thumb_halfword_store() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x81D1u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_write(2, 1, 2, 14),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, 0xA5A5_3456)?;
            register_file.write_register(2, STORE_BASE_ADDRESS + 1)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared unaligned halfword store to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(read_halfword(&machine, STORE_BASE_ADDRESS + 14), 0x3456);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
    assert_eq!(
        counters.prepared_direct_memory_runtime_guard_reason_counts()[GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::UnalignedAddress.index()],
        0
    );
}

#[test]
fn prepared_direct_memory_opcode_direct_sign_extends_unaligned_thumb_register_offset_signed_halfword_load() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x5ED1u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    let payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(
        Vec::new(),
        vec![GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_kind(
                ENTRY_ADDRESS,
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
                1,
            ),
            GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(
                1,
                1,
                GbaMachineArm7tdmiPreparedRegisterEffectPayload::default(),
                true,
            ),
        )],
    );
    machine.import_static_arm7tdmi_prepared_payloads(&payload_imports);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_halfword(&mut machine, LOAD_BASE_ADDRESS, 0x8012);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(2, LOAD_BASE_ADDRESS)?;
            register_file.write_register(3, 1)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared opcode-direct signed halfword load to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0xFFFF_FF80);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
    assert_eq!(
        counters.prepared_direct_memory_runtime_guard_reason_counts()[GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::UnalignedAddress.index()],
        0
    );
}

#[test]
fn prepared_direct_memory_entry_guards_read_only_static_exit_mismatch() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6851u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_word(&mut machine, LOAD_BASE_ADDRESS + 4, 0x2468_ACE0);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, LOAD_BASE_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();
    let initial_r1 = machine.arm7tdmi_register_file().read_register(1).unwrap();
    let initial_program_counter = machine
        .arm7tdmi_register_file()
        .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
        .unwrap();
    let register_payload = GbaMachineArm7tdmiPreparedRegisterEffectPayload::from_ops(&[
        GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbAddressOperation(ThumbAddressOperationEffect::AddToRegister {
            destination_register_index: 1,
            base_register_index: 1,
            immediate_offset: 1,
        }),
    ]);
    let direct_memory_payload = GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(2, 1, register_payload, false);
    let run_contract = GbaMachineArm7tdmiPreparedStaticEntryContract::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 64, 2, ENTRY_ADDRESS + 6);

    let prepared_run_step = machine
        .try_execute_prepared_static_composed_direct_memory_layout_effect_block_entry_run(
            run_contract,
            EffectGraphMemoryEffectLayout::direct_read(2, 1, 4, 4),
            direct_memory_payload,
            GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute::LayoutSingleMemoryOp,
            EffectGraphPreparedExitContract::static_fallthrough(u64::from(ENTRY_ADDRESS + 6)),
            false,
        )
        .unwrap();

    assert!(prepared_run_step.is_none());
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), initial_r1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        initial_program_counter
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(
        counters.prepared_direct_memory_runtime_guard_reason_counts()[GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::StaticExitMismatch.index()],
        1
    );
}

#[test]
fn prepared_direct_memory_single_read_guards_static_exit_mismatch_without_commit() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6851u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_word(&mut machine, LOAD_BASE_ADDRESS + 4, 0x2468_ACE0);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, LOAD_BASE_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();
    let initial_r1 = machine.arm7tdmi_register_file().read_register(1).unwrap();
    let initial_program_counter = machine
        .arm7tdmi_register_file()
        .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
        .unwrap();
    let run_contract = GbaMachineArm7tdmiPreparedStaticEntryContract::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 64, 1, ENTRY_ADDRESS + 4);

    let prepared_run_step = machine
        .try_execute_prepared_static_direct_memory_layout_effect_block_entry_run(
            run_contract,
            EffectGraphMemoryEffectLayout::direct_read(2, 1, 4, 4),
            EffectGraphPreparedExitContract::static_fallthrough(u64::from(ENTRY_ADDRESS + 4)),
        )
        .unwrap();

    assert!(prepared_run_step.is_none());
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), initial_r1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        initial_program_counter
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(
        counters.prepared_direct_memory_runtime_guard_reason_counts()[GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::StaticExitMismatch.index()],
        1
    );
}

#[test]
fn prepared_direct_memory_store_static_exit_mismatch_stops_without_replay() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x2101u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x6011u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, STORE_BASE_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();
    let register_payload = GbaMachineArm7tdmiPreparedRegisterEffectPayload::from_ops(&[GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbDataProcessing(
        emulation_arm_interpreter::ThumbDataProcessingEffect::MoveImmediate {
            register_index: 1,
            immediate: 1,
        },
    )]);
    let direct_memory_payload = GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(2, 1 << 1, register_payload, false);
    let run_contract = GbaMachineArm7tdmiPreparedStaticEntryContract::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 64, 2, ENTRY_ADDRESS + 6);

    let prepared_run_step = machine
        .try_execute_prepared_static_composed_direct_memory_layout_effect_block_entry_run(
            run_contract,
            EffectGraphMemoryEffectLayout::direct_write(2, 1, 4, 0),
            direct_memory_payload,
            GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute::LayoutSingleMemoryOp,
            EffectGraphPreparedExitContract::static_fallthrough(u64::from(ENTRY_ADDRESS + 6)),
            false,
        )
        .unwrap()
        .expect("expected prepared store mismatch to complete without replay fallback");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert!(prepared_run_step.requires_runtime_flush_after_read());
    assert!(prepared_run_step.suppresses_prepared_static_entry_after_run());
    assert_eq!(read_word(&machine, STORE_BASE_ADDRESS), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 8
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(
        counters.prepared_direct_memory_runtime_guard_reason_counts()[GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::StaticExitMismatch.index()],
        1
    );
}

#[test]
fn prepared_direct_memory_entry_executes_imported_arm_load_layout() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..4].copy_from_slice(&0xE592_1004u32.to_le_bytes());
    rom_bytes[4..8].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Arm,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_read(2, 1, 4, 4),
        ),
    ]);
    initialize_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_word(&mut machine, LOAD_BASE_ADDRESS + 4, 0x1357_9BDF);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, LOAD_BASE_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 64)
        .unwrap()
        .expect("expected prepared ARM direct-memory run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x1357_9BDF);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 12
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_terminal_arm_unconditional_branch_exit() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..4].copy_from_slice(&0xE592_1004u32.to_le_bytes());
    rom_bytes[4..8].copy_from_slice(&0xEAFF_FFFDu32.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Arm,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_read(2, 1, 4, 4),
            EffectGraphPreparedExitContract::unconditional_branch(u64::from(ENTRY_ADDRESS + 4), 0xEAFF_FFFD, u64::from(ENTRY_ADDRESS + 8)),
        ),
    ]);
    initialize_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_word(&mut machine, LOAD_BASE_ADDRESS + 4, 0x2468_1357);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, LOAD_BASE_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 64)
        .unwrap()
        .expect("expected prepared ARM direct-memory branch run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x2468_1357);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 8
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_terminal_arm_conditional_branch_exit() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..4].copy_from_slice(&0xE592_1004u32.to_le_bytes());
    rom_bytes[4..8].copy_from_slice(&0x1AFF_FFFDu32.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Arm,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_read(2, 1, 4, 4),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 4),
                0x1AFF_FFFD,
                u64::from(ENTRY_ADDRESS + 16),
                u64::from(ENTRY_ADDRESS + 8),
            ),
        ),
    ]);
    initialize_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_word(&mut machine, LOAD_BASE_ADDRESS + 4, 0x89AB_CDEF);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, LOAD_BASE_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 64)
        .unwrap()
        .expect("expected prepared ARM direct-memory conditional branch run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x89AB_CDEF);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 8
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_multiple_thumb_immediate_loads_without_aggregate_layout() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6851u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x6893u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::none(),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_word(&mut machine, LOAD_BASE_ADDRESS + 4, 0x1111_2222);
    write_word(&mut machine, LOAD_BASE_ADDRESS + 8, 0x3333_4444);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, LOAD_BASE_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 64)
        .unwrap()
        .expect("expected prepared multi direct-memory run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x1111_2222);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x3333_4444);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(
        counters.prepared_effect_block_entry_execution_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory.index()],
        1
    );
    assert_eq!(
        counters.prepared_effect_block_entry_execution_class_instruction_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory.index()],
        2
    );
    assert_eq!(
        counters.prepared_effect_block_entry_execution_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::CachedFallback.index()],
        0
    );
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_commits_opcode_prefix_when_later_op_exceeds_budget() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;

    fn build_machine() -> GbaMachine {
        let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
        rom_bytes[0..2].copy_from_slice(&0x6851u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x6893u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
        let mut machine = GbaMachine::new().unwrap();
        machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        machine.set_execution_diagnostics_enabled(false);
        machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
                ENTRY_ADDRESS,
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
                2,
                EffectGraphMemoryEffectLayout::none(),
            ),
        ]);
        initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
        write_word(&mut machine, LOAD_BASE_ADDRESS + 4, 0x1111_2222);
        write_word(&mut machine, LOAD_BASE_ADDRESS + 8, 0x3333_4444);
        machine
            .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, LOAD_BASE_ADDRESS))
            .unwrap();
        machine.set_arm7tdmi_performance_counters_enabled(true);
        machine.reset_arm7tdmi_performance_counters();
        machine
    }

    let mut full_budget_machine = build_machine();
    let full_budget_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut full_budget_machine);
    let full_budget_run_step = execute_prepared_static_span_run_for_source(&mut full_budget_machine, full_budget_static_source, 64)
        .unwrap()
        .expect("expected full-budget prepared multi direct-memory run to execute");
    assert_eq!(full_budget_run_step.executed_instruction_count(), 2);

    let mut prefix_run = None;
    for cycle_budget in 1..full_budget_run_step.cycle_count() {
        let mut prefix_budget_machine = build_machine();
        let prefix_budget_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut prefix_budget_machine);
        let Some(prefix_run_step) = execute_prepared_static_span_run_for_source(&mut prefix_budget_machine, prefix_budget_static_source, cycle_budget).unwrap()
        else {
            continue;
        };
        if prefix_run_step.executed_instruction_count() == 1 {
            prefix_run = Some((prefix_budget_machine, prefix_run_step));
            break;
        }
    }

    let (prefix_budget_machine, prefix_run_step) = prefix_run.expect("expected a budget that commits one prepared direct-memory op");
    assert_ne!(prefix_run_step.cycle_count(), 0);
    assert_eq!(
        prefix_budget_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x1111_2222
    );
    assert_eq!(
        prefix_budget_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        0
    );
    assert_eq!(
        prefix_budget_machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 6
    );
    let counters = prefix_budget_machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_thumb_literal_load_without_aggregate_layout() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LITERAL_VALUE: u32 = 0xCAFE_BABE;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x4901u16.to_le_bytes());
    rom_bytes[8..12].copy_from_slice(&LITERAL_VALUE.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::none(),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared Thumb literal direct-memory run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), LITERAL_VALUE);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 6
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(
        counters.prepared_effect_block_entry_execution_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory.index()],
        1
    );
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_varied_thumb_pointer_chase_with_known_layout() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const POINTER_ADDRESS: u32 = 0x0200_2000;
    const DATA_ADDRESS: u32 = 0x0200_3000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x4804u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x6800u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x8880u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x4284u16.to_le_bytes());
    rom_bytes[8..10].copy_from_slice(&0xDA01u16.to_le_bytes());
    rom_bytes[20..24].copy_from_slice(&POINTER_ADDRESS.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            4,
            EffectGraphMemoryEffectLayout::direct_read(0, 0, 2, 4),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 8),
                0xDA01,
                u64::from(ENTRY_ADDRESS + 14),
                u64::from(ENTRY_ADDRESS + 18),
            ),
        ),
    ]);
    write_word(&mut machine, POINTER_ADDRESS, DATA_ADDRESS);
    write_halfword(&mut machine, DATA_ADDRESS + 4, 5);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(4, 7))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 128)
        .unwrap()
        .expect("expected prepared varied Thumb direct-memory pointer chase to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 5);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 5);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 18
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 5);
    assert_eq!(
        counters.prepared_effect_block_entry_execution_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory.index()],
        1
    );
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_arm_literal_load_without_aggregate_layout() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LITERAL_VALUE: u32 = 0xA5A5_5A5A;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..4].copy_from_slice(&0xE59F_1004u32.to_le_bytes());
    rom_bytes[12..16].copy_from_slice(&LITERAL_VALUE.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Arm,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::none(),
        ),
    ]);
    initialize_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared ARM literal direct-memory run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), LITERAL_VALUE);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 12
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(
        counters.prepared_effect_block_entry_execution_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory.index()],
        1
    );
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_multiple_arm_immediate_loads_without_aggregate_layout() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..4].copy_from_slice(&0xE592_1004u32.to_le_bytes());
    rom_bytes[4..8].copy_from_slice(&0xE592_3008u32.to_le_bytes());
    rom_bytes[8..12].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Arm,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::none(),
        ),
    ]);
    initialize_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_word(&mut machine, LOAD_BASE_ADDRESS + 4, 0x1111_2222);
    write_word(&mut machine, LOAD_BASE_ADDRESS + 8, 0x3333_4444);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, LOAD_BASE_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared ARM multi direct-memory run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x1111_2222);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x3333_4444);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 16
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(
        counters.prepared_effect_block_entry_execution_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory.index()],
        1
    );
    assert_eq!(
        counters.prepared_effect_block_entry_execution_class_instruction_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory.index()],
        2
    );
    assert_eq!(
        counters.prepared_effect_block_entry_execution_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::CachedFallback.index()],
        0
    );
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_arm_negative_offset_loads_without_aggregate_layout() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2010;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..4].copy_from_slice(&0xE512_1004u32.to_le_bytes());
    rom_bytes[4..8].copy_from_slice(&0xE712_4003u32.to_le_bytes());
    rom_bytes[8..12].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Arm,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::none(),
        ),
    ]);
    initialize_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_word(&mut machine, LOAD_BASE_ADDRESS - 4, 0x1111_2222);
    write_word(&mut machine, LOAD_BASE_ADDRESS - 8, 0x3333_4444);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(2, LOAD_BASE_ADDRESS)?;
            register_file.write_register(3, 8)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared ARM subtract-offset direct-memory run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x1111_2222);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 0x3333_4444);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 16
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(
        counters.prepared_effect_block_entry_execution_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory.index()],
        1
    );
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_arm_negative_offset_stores_without_aggregate_layout() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_BASE_ADDRESS: u32 = 0x0200_2010;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..4].copy_from_slice(&0xE502_1004u32.to_le_bytes());
    rom_bytes[4..8].copy_from_slice(&0xE702_4003u32.to_le_bytes());
    rom_bytes[8..12].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Arm,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::none(),
        ),
    ]);
    initialize_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, 0x1111_2222)?;
            register_file.write_register(2, STORE_BASE_ADDRESS)?;
            register_file.write_register(3, 8)?;
            register_file.write_register(4, 0x3333_4444)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared ARM subtract-offset store run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(read_word(&machine, STORE_BASE_ADDRESS - 4), 0x1111_2222);
    assert_eq!(read_word(&machine, STORE_BASE_ADDRESS - 8), 0x3333_4444);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(
        counters.prepared_effect_block_entry_execution_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory.index()],
        1
    );
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_arm_program_counter_source_stores_without_aggregate_layout() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..4].copy_from_slice(&0xE582_F004u32.to_le_bytes());
    rom_bytes[4..8].copy_from_slice(&0xE1C2_F0B8u32.to_le_bytes());
    rom_bytes[8..12].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Arm,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::none(),
        ),
    ]);
    initialize_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, STORE_BASE_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared ARM PC-source store run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(read_word(&machine, STORE_BASE_ADDRESS + 4), ENTRY_ADDRESS + 12);
    assert_eq!(read_halfword(&machine, STORE_BASE_ADDRESS + 8), ((ENTRY_ADDRESS + 16) & 0xFFFF) as u16);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(
        counters.prepared_effect_block_entry_execution_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory.index()],
        1
    );
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_arm_writeback_transfers_without_aggregate_layout() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..4].copy_from_slice(&0xE492_1004u32.to_le_bytes());
    rom_bytes[4..8].copy_from_slice(&0xE5A2_3004u32.to_le_bytes());
    rom_bytes[8..12].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Arm,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::none(),
        ),
    ]);
    initialize_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_word(&mut machine, BASE_ADDRESS, 0x1111_2222);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(2, BASE_ADDRESS)?;
            register_file.write_register(3, 0x3333_4444)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared ARM writeback direct-memory run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x1111_2222);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), BASE_ADDRESS + 8);
    assert_eq!(read_word(&machine, BASE_ADDRESS + 8), 0x3333_4444);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(
        counters.prepared_effect_block_entry_execution_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory.index()],
        1
    );
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_arm_halfword_writeback_transfers_without_aggregate_layout() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const BASE_ADDRESS: u32 = 0x0200_2000;
    const STORE_ADDRESS: u32 = 0x0200_2040;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..4].copy_from_slice(&0xE1F2_13B4u32.to_le_bytes());
    rom_bytes[4..8].copy_from_slice(&0xE003_40B5u32.to_le_bytes());
    rom_bytes[8..12].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Arm,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::none(),
        ),
    ]);
    initialize_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_halfword(&mut machine, BASE_ADDRESS + 0x34, 0x7788);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(2, BASE_ADDRESS)?;
            register_file.write_register(3, STORE_ADDRESS)?;
            register_file.write_register(4, 0x0000_99AA)?;
            register_file.write_register(5, 4)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared ARM halfword writeback direct-memory run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x7788);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), BASE_ADDRESS + 0x34);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), STORE_ADDRESS - 4);
    assert_eq!(read_halfword(&machine, STORE_ADDRESS), 0x99AA);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(
        counters.prepared_effect_block_entry_execution_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory.index()],
        1
    );
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_multiple_arm_immediate_stores_without_aggregate_layout() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..4].copy_from_slice(&0xE582_1004u32.to_le_bytes());
    rom_bytes[4..8].copy_from_slice(&0xE582_3008u32.to_le_bytes());
    rom_bytes[8..12].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Arm,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::none(),
        ),
    ]);
    initialize_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, 0x1111_2222)?;
            register_file.write_register(2, STORE_BASE_ADDRESS)?;
            register_file.write_register(3, 0x3333_4444)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared ARM multi store run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(read_word(&machine, STORE_BASE_ADDRESS + 4), 0x1111_2222);
    assert_eq!(read_word(&machine, STORE_BASE_ADDRESS + 8), 0x3333_4444);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 16
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_multiple_arm_immediate_loads_with_terminal_branch_exit() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..4].copy_from_slice(&0xE592_1004u32.to_le_bytes());
    rom_bytes[4..8].copy_from_slice(&0xE592_3008u32.to_le_bytes());
    rom_bytes[8..12].copy_from_slice(&0xEAFF_FFFCu32.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Arm,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::none(),
            EffectGraphPreparedExitContract::unconditional_branch(u64::from(ENTRY_ADDRESS + 8), 0xEAFF_FFFC, u64::from(ENTRY_ADDRESS + 8)),
        ),
    ]);
    initialize_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_word(&mut machine, LOAD_BASE_ADDRESS + 4, 0x5555_AAAA);
    write_word(&mut machine, LOAD_BASE_ADDRESS + 8, 0xAAAA_5555);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, LOAD_BASE_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared ARM multi direct-memory terminal branch run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 3);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x5555_AAAA);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0xAAAA_5555);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 8
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 3);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_multiple_arm_immediate_halfword_transfers_without_aggregate_layout() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const TRANSFER_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..4].copy_from_slice(&0xE1D2_10B4u32.to_le_bytes());
    rom_bytes[4..8].copy_from_slice(&0xE1C2_30B8u32.to_le_bytes());
    rom_bytes[8..12].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Arm,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::none(),
        ),
    ]);
    initialize_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_halfword(&mut machine, TRANSFER_BASE_ADDRESS + 4, 0x1357);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(2, TRANSFER_BASE_ADDRESS)?;
            register_file.write_register(3, 0x2468)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared ARM halfword direct-memory run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x1357);
    assert_eq!(read_halfword(&machine, TRANSFER_BASE_ADDRESS + 8), 0x2468);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 16
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_arm_register_prefix_load_layout() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..4].copy_from_slice(&0xE282_2004u32.to_le_bytes());
    rom_bytes[4..8].copy_from_slice(&0xE592_1000u32.to_le_bytes());
    rom_bytes[8..12].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Arm,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::direct_read(2, 1, 4, 0),
        ),
    ]);
    initialize_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_word(&mut machine, LOAD_BASE_ADDRESS + 4, 0x4567_89AB);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, LOAD_BASE_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared ARM register-prefix direct-memory run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x4567_89AB);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), LOAD_BASE_ADDRESS + 4);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 16
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_arm_register_suffix_load_without_aggregate_layout() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..4].copy_from_slice(&0xE592_1004u32.to_le_bytes());
    rom_bytes[4..8].copy_from_slice(&0xE281_1001u32.to_le_bytes());
    rom_bytes[8..12].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Arm,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::none(),
        ),
    ]);
    initialize_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_word(&mut machine, LOAD_BASE_ADDRESS + 4, 0x0000_0010);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, LOAD_BASE_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared ARM register-suffix direct-memory run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0000_0011);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 16
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_thumb_register_prefix_store_layout() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x21ABu16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x6011u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::direct_write(2, 1, 4, 0),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, STORE_BASE_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected composed prepared direct-memory run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(read_word(&machine, STORE_BASE_ADDRESS), 0x0000_00AB);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 8
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_thumb_waitcnt_halfword_store_with_runtime_flush() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const WAITCNT_ADDRESS: u32 = 0x0400_0000 + GBA_IO_REGISTER_WAITCNT_OFFSET as u32;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8010u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_write(2, 0, 2, 0),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0000_4014)?;
            register_file.write_register(2, WAITCNT_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared WAITCNT halfword store to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert!(prepared_run_step.requires_runtime_flush_after_read());
    assert_eq!(read_halfword(&machine, WAITCNT_ADDRESS), 0x4014);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 6
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_thumb_timer_halfword_store_with_runtime_flush() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const TM0CNT_HI_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_TM0CNT_HI_OFFSET as u32;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8010u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_write(2, 0, 2, 0),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0000_0080)?;
            register_file.write_register(2, TM0CNT_HI_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared timer halfword store to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert!(prepared_run_step.requires_runtime_flush_after_read());
    assert!(!prepared_run_step.requires_post_instruction_dma_service());
    assert_eq!(read_halfword(&machine, TM0CNT_HI_ADDRESS), 0x0080);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_thumb_timer_word_store_with_runtime_flush() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const TM0CNT_LO_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_TM0CNT_LO_OFFSET as u32;
    const TM0CNT_HI_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_TM0CNT_HI_OFFSET as u32;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6011u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_write(2, 1, 4, 0),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, 0x0080_1234)?;
            register_file.write_register(2, TM0CNT_LO_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared timer word store to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert!(prepared_run_step.requires_runtime_flush_after_read());
    assert!(!prepared_run_step.requires_post_instruction_dma_service());
    assert_eq!(read_halfword(&machine, TM0CNT_LO_ADDRESS), 0x1234);
    assert_eq!(read_halfword(&machine, TM0CNT_HI_ADDRESS), 0x0080);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_thumb_ppu_halfword_store_with_runtime_flush() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const DISPCNT_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_DISPCNT_OFFSET as u32;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8010u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_write(2, 0, 2, 0),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0000_0080)?;
            register_file.write_register(2, DISPCNT_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared PPU halfword store to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert!(prepared_run_step.requires_runtime_flush_after_read());
    assert!(!prepared_run_step.requires_post_instruction_dma_service());
    assert_eq!(read_halfword(&machine, DISPCNT_ADDRESS), 0x0080);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
    assert_eq!(
        counters.prepared_direct_memory_runtime_guard_reason_counts()[GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::StoreTargetUnavailable.index()],
        0
    );
}

#[test]
fn prepared_direct_memory_entry_executes_thumb_interrupt_control_halfword_store_with_runtime_flush() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const IE_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_IE_OFFSET as u32;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8010u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_write(2, 0, 2, 0),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, GbaInterruptKind::VBlank.bit_mask() as u32)?;
            register_file.write_register(2, IE_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared interrupt-control halfword store to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert!(prepared_run_step.requires_runtime_flush_after_read());
    assert!(!prepared_run_step.requires_post_instruction_dma_service());
    assert_eq!(read_halfword(&machine, IE_ADDRESS), GbaInterruptKind::VBlank.bit_mask());
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
    assert_eq!(
        counters.prepared_direct_memory_runtime_guard_reason_counts()[GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::StoreTargetUnavailable.index()],
        0
    );
}

#[test]
fn prepared_direct_memory_entry_executes_thumb_interrupt_control_word_store_with_runtime_flush() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const IE_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_IE_OFFSET as u32;
    const IF_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_IF_OFFSET as u32;
    let interrupt_mask = GbaInterruptKind::VBlank.bit_mask();
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6011u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            request_interrupt(register_bank, GbaInterruptKind::VBlank);
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)
        })
        .unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_write(2, 1, 4, 0),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, (u32::from(interrupt_mask) << 16) | u32::from(interrupt_mask))?;
            register_file.write_register(2, IE_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared interrupt-control word store to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert!(prepared_run_step.requires_runtime_flush_after_read());
    assert!(!prepared_run_step.requires_post_instruction_dma_service());
    assert_eq!(read_halfword(&machine, IE_ADDRESS), interrupt_mask);
    assert_eq!(read_halfword(&machine, IF_ADDRESS) & interrupt_mask, 0);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
    assert_eq!(
        counters.prepared_direct_memory_runtime_guard_reason_counts()[GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::StoreTargetUnavailable.index()],
        0
    );
}

#[test]
fn prepared_direct_memory_entry_rejects_interrupt_control_word_store_when_pending_irq_would_become_serviceable() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const IE_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_IE_OFFSET as u32;
    const IF_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_IF_OFFSET as u32;
    let interrupt_mask = GbaInterruptKind::VBlank.bit_mask();
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6011u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            request_interrupt(register_bank, GbaInterruptKind::VBlank);
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)
        })
        .unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_write(2, 1, 4, 0),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, u32::from(interrupt_mask))?;
            register_file.write_register(2, IE_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64).unwrap();

    assert!(prepared_run_step.is_none());
    assert_eq!(read_halfword(&machine, IE_ADDRESS), 0);
    assert_eq!(read_halfword(&machine, IF_ADDRESS) & interrupt_mask, interrupt_mask);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(
        counters.prepared_direct_memory_runtime_guard_reason_counts()[GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::StoreTargetUnavailable.index()],
        1
    );
}

#[test]
fn prepared_direct_memory_entry_executes_thumb_key_control_halfword_store_with_runtime_flush() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const KEYCNT_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_KEYCNT_OFFSET as u32;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8010u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_write(2, 0, 2, 0),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0000_4001)?;
            register_file.write_register(2, KEYCNT_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared key-control halfword store to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert!(prepared_run_step.requires_runtime_flush_after_read());
    assert!(!prepared_run_step.requires_post_instruction_dma_service());
    assert_eq!(read_halfword(&machine, KEYCNT_ADDRESS), 0x4001);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
    assert_eq!(
        counters.prepared_direct_memory_runtime_guard_reason_counts()[GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::StoreTargetUnavailable.index()],
        0
    );
}

#[test]
fn prepared_direct_memory_entry_executes_thumb_joy_control_halfword_store_with_runtime_flush() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const JOYCNT_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_JOYCNT_OFFSET as u32;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8010u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.write_serial_mode_control(0xC000).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_write(2, 0, 2, 0),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0000_0040)?;
            register_file.write_register(2, JOYCNT_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared joy-control halfword store to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert!(prepared_run_step.requires_runtime_flush_after_read());
    assert!(!prepared_run_step.requires_post_instruction_dma_service());
    assert_eq!(read_halfword(&machine, JOYCNT_ADDRESS), 0x0040);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
    assert_eq!(
        counters.prepared_direct_memory_runtime_guard_reason_counts()[GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::StoreTargetUnavailable.index()],
        0
    );
}

#[test]
fn prepared_direct_memory_entry_executes_thumb_dispstat_halfword_load() {
    const DISPSTAT_TEST_VALUE: u16 = 0x0036;

    assert_prepared_direct_memory_thumb_io_halfword_load_executes(GBA_IO_REGISTER_DISPSTAT_OFFSET, DISPSTAT_TEST_VALUE, |machine| {
        machine
            .memory_map
            .with_io_register_bank_mut(|register_bank| {
                register_bank.write_visible_readback_halfword(GBA_IO_REGISTER_DISPSTAT_OFFSET, DISPSTAT_TEST_VALUE);
                Ok(())
            })
            .unwrap();
    });
}

#[test]
fn prepared_direct_memory_entry_executes_thumb_vcount_halfword_load() {
    const VCOUNT_TEST_VALUE: u16 = 0x00A5;

    assert_prepared_direct_memory_thumb_io_halfword_load_executes(GBA_IO_REGISTER_VCOUNT_OFFSET, VCOUNT_TEST_VALUE, |machine| {
        machine
            .memory_map
            .with_io_register_bank_mut(|register_bank| {
                register_bank.write_visible_readback_halfword(GBA_IO_REGISTER_VCOUNT_OFFSET, VCOUNT_TEST_VALUE);
                Ok(())
            })
            .unwrap();
    });
}

#[test]
fn prepared_direct_memory_entry_executes_thumb_key_input_halfword_load() {
    const KEYINPUT_TEST_VALUE: u16 = 0x02F7;

    assert_prepared_direct_memory_thumb_io_halfword_load_executes(GBA_IO_REGISTER_KEYINPUT_OFFSET, KEYINPUT_TEST_VALUE, |machine| {
        machine
            .memory_map
            .with_io_register_bank_mut(|register_bank| {
                register_bank.set_key_input_register_value(KEYINPUT_TEST_VALUE);
                Ok(())
            })
            .unwrap();
    });
}

#[test]
fn prepared_direct_memory_entry_executes_thumb_waitcnt_halfword_load() {
    const WAITCNT_TEST_VALUE: u16 = 0x4014;

    assert_prepared_direct_memory_thumb_io_halfword_load_executes(GBA_IO_REGISTER_WAITCNT_OFFSET, WAITCNT_TEST_VALUE, |machine| {
        machine
            .memory_map
            .with_io_register_bank_mut(|register_bank| {
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), WAITCNT_TEST_VALUE)?;
                Ok(())
            })
            .unwrap();
    });
}

#[test]
fn prepared_direct_memory_entry_executes_thumb_dma_count_halfword_load() {
    const DMA_COUNT_TEST_VALUE: u16 = 0x0123;

    assert_prepared_direct_memory_thumb_io_halfword_load_executes(GBA_IO_REGISTER_DMA2CNT_LO_OFFSET, DMA_COUNT_TEST_VALUE, |machine| {
        machine
            .memory_map
            .with_io_register_bank_mut(|register_bank| {
                register_bank.write_visible_readback_halfword(GBA_IO_REGISTER_DMA2CNT_LO_OFFSET, DMA_COUNT_TEST_VALUE);
                Ok(())
            })
            .unwrap();
    });
}

#[test]
fn prepared_direct_memory_entry_executes_thumb_dma_count_control_word_load() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const DMA_COUNT_CONTROL_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_DMA2CNT_LO_OFFSET as u32;
    const DMA_COUNT_TEST_VALUE: u16 = 0x0123;
    const DMA_CONTROL_TEST_VALUE: u16 = 0x8456;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6810u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_visible_readback_halfword(GBA_IO_REGISTER_DMA2CNT_LO_OFFSET, DMA_COUNT_TEST_VALUE);
            register_bank.write_visible_readback_halfword(GBA_IO_REGISTER_DMA2CNT_HI_OFFSET, DMA_CONTROL_TEST_VALUE);
            Ok(())
        })
        .unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_read(2, 0, 4, 0),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, DMA_COUNT_CONTROL_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared DMA count/control word load to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert!(!prepared_run_step.requires_runtime_flush_after_read());
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(0).unwrap(),
        u32::from(DMA_COUNT_TEST_VALUE) | (u32::from(DMA_CONTROL_TEST_VALUE) << 16)
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
    assert_eq!(
        counters.prepared_direct_memory_runtime_guard_reason_counts()
            [GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::LoadSurfaceRuntimeEventful.index()],
        0
    );
}

#[test]
fn prepared_direct_memory_entry_executes_thumb_timer_control_halfword_load() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const TM0CNT_HI_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_TM0CNT_HI_OFFSET as u32;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8810u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .timer_controller
        .write_control(machine.memory_map.io_register_bank_mut().unwrap(), GbaTimerId::Timer0, 0x0080)
        .unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_read(2, 0, 2, 0),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, TM0CNT_HI_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared timer control halfword load to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert!(!prepared_run_step.requires_runtime_flush_after_read());
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0080);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_thumb_sound_psg_mix_control_halfword_load() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const SOUNDCNT_LO_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET as u32;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8810u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET), 0xFFFF))
        .unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_read(2, 0, 2, 0),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, SOUNDCNT_LO_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared sound PSG mix control halfword load to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert!(!prepared_run_step.requires_runtime_flush_after_read());
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0xFF77);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_thumb_sound_psg_mix_control_byte_load() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const SOUNDCNT_LO_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET as u32;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x7810u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET), 0xFFFF))
        .unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_read(2, 0, 1, 0),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, SOUNDCNT_LO_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared sound PSG mix control byte load to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert!(!prepared_run_step.requires_runtime_flush_after_read());
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x77);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_thumb_audio_halfword_store_with_replay() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const SOUNDCNT_X_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_SOUNDCNT_X_OFFSET as u32;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8010u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_write(2, 0, 2, 0),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0000_0080)?;
            register_file.write_register(2, SOUNDCNT_X_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared audio halfword store to execute");

    let audio_mmio_replay_step = prepared_run_step
        .audio_mmio_replay_step()
        .expect("prepared audio MMIO store should carry a timed replay plan");
    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert!(prepared_run_step.requires_runtime_flush_after_read());
    assert_eq!(audio_mmio_replay_step.preceding_cycle_count(), 0);
    assert_eq!(audio_mmio_replay_step.instruction_cycle_count(), prepared_run_step.cycle_count());
    assert_eq!(audio_mmio_replay_step.replay_plan().write_event_count(), 1);
    assert_eq!(read_halfword(&machine, SOUNDCNT_X_ADDRESS), 0x0080);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn step_services_prepared_direct_memory_audio_halfword_store_with_replay() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const SOUNDCNT_X_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_SOUNDCNT_X_OFFSET as u32;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8010u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_write(2, 0, 2, 0),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0000_0080)?;
            register_file.write_register(2, SOUNDCNT_X_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    machine.step(64).unwrap();

    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(read_halfword(&machine, SOUNDCNT_X_ADDRESS), 0x0080);
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
    assert_eq!(counters.generic_runtime_flush_after_audio_replay_unsafe_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_thumb_dma_immediate_control_store_with_post_dma_service() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const DMA3CNT_HI_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_DMA3CNT_HI_OFFSET as u32;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8010u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_write(2, 0, 2, 0),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0000_8000)?;
            register_file.write_register(2, DMA3CNT_HI_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared DMA immediate control store to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert!(!prepared_run_step.requires_runtime_flush_after_read());
    assert!(prepared_run_step.requires_post_instruction_dma_service());
    assert_eq!(read_halfword(&machine, DMA3CNT_HI_ADDRESS), 0x8000);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_commits_composed_prefix_when_later_op_exceeds_budget() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_BASE_ADDRESS: u32 = 0x0200_2000;

    fn build_machine() -> GbaMachine {
        let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
        rom_bytes[0..2].copy_from_slice(&0x21ABu16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x6011u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
        let mut machine = GbaMachine::new().unwrap();
        machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        machine.set_execution_diagnostics_enabled(false);
        machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
                ENTRY_ADDRESS,
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
                2,
                EffectGraphMemoryEffectLayout::direct_write(2, 1, 4, 0),
            ),
        ]);
        initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
        machine
            .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, STORE_BASE_ADDRESS))
            .unwrap();
        machine.set_arm7tdmi_performance_counters_enabled(true);
        machine.reset_arm7tdmi_performance_counters();
        machine
    }

    let mut full_budget_machine = build_machine();
    let full_budget_run_step = execute_prepared_static_span_run_for_current_execution(&mut full_budget_machine, 64)
        .unwrap()
        .expect("expected full-budget composed prepared direct-memory run to execute");
    assert_eq!(full_budget_run_step.executed_instruction_count(), 2);

    let mut prefix_run = None;
    for cycle_budget in 1..full_budget_run_step.cycle_count() {
        let mut prefix_budget_machine = build_machine();
        let Some(prefix_run_step) = execute_prepared_static_span_run_for_current_execution(&mut prefix_budget_machine, cycle_budget).unwrap() else {
            continue;
        };
        if prefix_run_step.executed_instruction_count() == 1 {
            prefix_run = Some((prefix_budget_machine, prefix_run_step));
            break;
        }
    }

    let (prefix_budget_machine, prefix_run_step) = prefix_run.expect("expected a budget that commits one composed prepared direct-memory op");
    assert_ne!(prefix_run_step.cycle_count(), 0);
    assert_eq!(
        prefix_budget_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xAB
    );
    assert_eq!(read_word(&prefix_budget_machine, STORE_BASE_ADDRESS), 0);
    assert_eq!(
        prefix_budget_machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 6
    );
    let counters = prefix_budget_machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_thumb_register_suffix_load_layout() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6851u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x3101u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::direct_read(2, 1, 4, 4),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_word(&mut machine, LOAD_BASE_ADDRESS + 4, 0x0000_0010);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, LOAD_BASE_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected composed prepared direct-memory load suffix run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0000_0011);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 8
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_thumb_register_prefix_and_register_op_suffix_load_layout() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x2101u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x8810u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x4030u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x4301u16.to_le_bytes());
    rom_bytes[8..10].copy_from_slice(&0x3202u16.to_le_bytes());
    rom_bytes[10..12].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            5,
            EffectGraphMemoryEffectLayout::direct_read(2, 0, 2, 0),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_halfword(&mut machine, LOAD_BASE_ADDRESS, 0x00F3);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(2, LOAD_BASE_ADDRESS)?;
            register_file.write_register(6, 0x000F)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected composed prepared direct-memory mixed run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 5);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0000_0003);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0000_0003);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), LOAD_BASE_ADDRESS + 2);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 14
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 5);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_terminal_thumb_conditional_branch_exit() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x2101u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x8810u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x4301u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0xD1FBu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            3,
            EffectGraphMemoryEffectLayout::direct_read(2, 0, 2, 0),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 6),
                0xD1FB,
                u64::from(ENTRY_ADDRESS + 12),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_halfword(&mut machine, LOAD_BASE_ADDRESS, 0);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, LOAD_BASE_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected composed prepared direct-memory branch run to execute");

    assert!(prepared_run_step.executed_instruction_count() > 4);
    assert_eq!(prepared_run_step.executed_instruction_count() % 4, 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 4
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(
        counters.prepared_effect_block_entry_execution_instruction_count(),
        prepared_run_step.executed_instruction_count() as u64
    );
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_hot_thumb_poll_terminal_branch() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x28A1u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::direct_read(3, 0, 0, 0),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 4),
                0xD1FC,
                u64::from(ENTRY_ADDRESS + 10),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_halfword(&mut machine, LOAD_BASE_ADDRESS, 0x00A1);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(3, LOAD_BASE_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected composed prepared hot poll direct-memory branch run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 3);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x00A1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 10
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 3);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_repeats_hot_thumb_poll_self_loop_under_budget() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x28A1u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::direct_read(3, 0, 0, 0),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 4),
                0xD1FC,
                u64::from(ENTRY_ADDRESS + 10),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_halfword(&mut machine, LOAD_BASE_ADDRESS, 0x0000);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(3, LOAD_BASE_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 512)
        .unwrap()
        .expect("expected composed prepared hot poll self-loop to execute repeatedly");

    assert!(prepared_run_step.executed_instruction_count() > 3);
    assert_eq!(prepared_run_step.executed_instruction_count() % 3, 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0000);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 4
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(
        counters.prepared_effect_block_entry_execution_instruction_count(),
        prepared_run_step.executed_instruction_count() as u64
    );
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_hot_thumb_poll_rejects_budget_before_partial_tail() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x28A1u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::direct_read(3, 0, 0, 0),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 4),
                0xD1FC,
                u64::from(ENTRY_ADDRESS + 10),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_halfword(&mut machine, LOAD_BASE_ADDRESS, 0x00A1);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(3, LOAD_BASE_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let entry_member = prepared_static_source.entry_member();
    assert_eq!(entry_member.op_count(), 2);
    assert_eq!(
        entry_member.direct_memory_payload_route(),
        crate::gba_machine::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute::OpcodeDirect
    );
    let entry_contract = prepared_static_entry_contract_for_source(&machine, prepared_static_source, 1);
    assert_eq!(entry_contract.max_cycle_count(), 1);
    let prepared_run_step = machine
        .execute_prepared_static_direct_memory_entry_run(
            entry_contract,
            entry_member.memory_effect_layout(),
            entry_member.exit_contract(),
            entry_member.prepared_direct_memory_payload_handle(),
            entry_member.direct_memory_payload_route(),
            false,
        )
        .unwrap();

    assert!(prepared_run_step.is_none());
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 4
    );
}

#[test]
fn prepared_direct_memory_poll_compare_tail_uses_head_backend_after_scalar_suppression() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const COMPARE_ADDRESS: u32 = ENTRY_ADDRESS + 2;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x28A1u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::direct_read(3, 0, 2, 0),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 4),
                0xD1FC,
                u64::from(ENTRY_ADDRESS + 10),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        COMPARE_ADDRESS,
        ArmExecutionMode::Thumb,
        1,
    )]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, COMPARE_ADDRESS);
    write_halfword(&mut machine, LOAD_BASE_ADDRESS, 0x0000);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x00A1)?;
            register_file.write_register(3, LOAD_BASE_ADDRESS)
        })
        .unwrap();
    let compare_source = prepared_static_block_entry_source_for_execution_address(&machine, COMPARE_ADDRESS, ArmExecutionMode::Thumb);
    let suppression_source = GbaMachineArm7tdmiPreparedRuntimeSuppressionSource::new(
        GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::PreparedBackendDeclined,
        GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload,
    );
    for _ in 0..8 {
        machine.record_prepared_static_entry_runtime_reject_for_source_with_suppression_source(compare_source, 64, suppression_source);
    }
    assert!(machine.prepared_static_runtime_is_suppressed_for_execution_address(COMPARE_ADDRESS, ArmExecutionMode::Thumb));
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();
    assert!(matches!(
        instruction_source,
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(_)
    ));
    assert_eq!(
        machine
            .arm7tdmi_cached_prepared_static_source
            .instruction_address(),
        ENTRY_ADDRESS,
        "poll-tail lookup should cache the recovered direct-memory head source"
    );
    assert_eq!(machine.arm7tdmi_cached_prepared_static_source.execution_mode(), ArmExecutionMode::Thumb);
    let GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(tail_source) = instruction_source else {
        unreachable!("asserted above")
    };
    let tail_run_contract =
        super::prepared_static_direct_memory_execution_block::GbaMachineArm7tdmiPreparedStaticDirectMemoryPollTailRunContract::from_tail_source(
            tail_source,
            GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(64),
        )
        .expect("expected direct-memory poll tail run contract");

    let prepared_run_step =
        super::prepared_static_direct_memory_execution_block::execute_prepared_static_direct_memory_poll_tail_run(&mut machine, &tail_run_contract)
            .unwrap()
            .expect("expected direct-memory poll tail to execute");

    assert_eq!(
        prepared_run_step
            .active_block_tail_run_step()
            .executed_instruction_count(),
        2
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 10
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn active_tail_direct_safe_run_can_carry_unsuppressed_direct_memory_poll_tail() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const COMPARE_ADDRESS: u32 = ENTRY_ADDRESS + 2;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x28A1u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .stage_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
            GbaMachineArm7tdmiRomBlockWarmupCandidate::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 3).with_memory_effect_start(),
        )
        .unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::direct_read(3, 0, 2, 0),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 4),
                0xD1FC,
                u64::from(ENTRY_ADDRESS + 10),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);
    machine.clear_active_arm7tdmi_block_cursor();
    let compare_tail_cursor = machine
        .activate_arm7tdmi_block_tail_cursor_for_execution(ArmExecutionMode::Thumb, COMPARE_ADDRESS)
        .unwrap()
        .expect("expected active compare-tail cursor");

    let instruction_source = super::active_tail_execution::prepared_static_direct_memory_poll_tail_source_after_direct_safe_active_tail_run(
        &mut machine,
        Some(&compare_tail_cursor),
    )
    .expect("expected direct-safe head run to carry the prepared direct-memory poll tail");
    let (GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(tail_source)
    | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTailAfterCurrentExecutionGuard(tail_source)) = instruction_source
    else {
        panic!("expected prepared direct-memory poll tail source");
    };
    assert_eq!(tail_source.instruction_address(), COMPARE_ADDRESS);
    assert_eq!(tail_source.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(
        machine
            .arm7tdmi_cached_prepared_static_source
            .instruction_address(),
        ENTRY_ADDRESS,
        "poll-tail lookup should cache the recovered direct-memory head source"
    );
}

#[test]
fn prepared_direct_memory_poll_tail_carries_suppressed_head_successor_on_taken_branch() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const COMPARE_ADDRESS: u32 = ENTRY_ADDRESS + 2;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x28A1u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::direct_read(3, 0, 2, 0),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 4),
                0xD1FC,
                u64::from(ENTRY_ADDRESS + 10),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        COMPARE_ADDRESS,
        ArmExecutionMode::Thumb,
        1,
    )]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, COMPARE_ADDRESS);
    write_halfword(&mut machine, LOAD_BASE_ADDRESS, 0x0000);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0000)?;
            register_file.write_register(3, LOAD_BASE_ADDRESS)
        })
        .unwrap();
    let head_source = prepared_static_block_entry_source_for_execution_address(&machine, ENTRY_ADDRESS, ArmExecutionMode::Thumb);
    let compare_source = prepared_static_block_entry_source_for_execution_address(&machine, COMPARE_ADDRESS, ArmExecutionMode::Thumb);
    let head_suppression_source = GbaMachineArm7tdmiPreparedRuntimeSuppressionSource::new(
        GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::RuntimeGuard,
        GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory,
    );
    let compare_suppression_source = GbaMachineArm7tdmiPreparedRuntimeSuppressionSource::new(
        GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::PreparedBackendDeclined,
        GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload,
    );
    for _ in 0..8 {
        machine.record_prepared_static_entry_runtime_reject_for_source_with_suppression_source(head_source, 64, head_suppression_source);
        machine.record_prepared_static_entry_runtime_reject_for_source_with_suppression_source(compare_source, 64, compare_suppression_source);
    }
    assert!(machine.prepared_static_runtime_is_suppressed_for_execution_address(ENTRY_ADDRESS, ArmExecutionMode::Thumb));
    assert!(machine.prepared_static_runtime_is_suppressed_for_execution_address(COMPARE_ADDRESS, ArmExecutionMode::Thumb));

    let instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();
    let GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(tail_source) = instruction_source else {
        panic!("expected prepared direct-memory poll tail source");
    };
    let tail_run_contract =
        super::prepared_static_direct_memory_execution_block::GbaMachineArm7tdmiPreparedStaticDirectMemoryPollTailRunContract::from_tail_source(
            tail_source,
            GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(96),
        )
        .expect("expected direct-memory poll tail run contract");

    let prepared_run_step =
        super::prepared_static_direct_memory_execution_block::execute_prepared_static_direct_memory_poll_tail_run(&mut machine, &tail_run_contract)
            .unwrap()
            .expect("expected direct-memory poll tail to execute");

    assert!(
        prepared_run_step
            .active_block_tail_run_step()
            .executed_instruction_count()
            >= 3
    );
    let successor_source = prepared_run_step
        .trusted_static_exit()
        .and_then(|trusted_static_exit| trusted_static_exit.successor_source())
        .expect("expected taken poll tail to carry its suppressed head successor");
    assert_eq!(successor_source.instruction_address(), ENTRY_ADDRESS);
    assert_eq!(successor_source.execution_mode(), ArmExecutionMode::Thumb);
    let instruction_source = super::prepared_static_or_standard_instruction_execution_source_for_trusted_static_exit(
        &mut machine,
        prepared_run_step
            .trusted_static_exit()
            .expect("expected trusted static exit"),
    )
    .expect("expected trusted successor source lookup");
    let GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(prepared_source) = instruction_source else {
        panic!("expected suppressed direct-memory head to reopen from trusted poll-tail successor");
    };
    assert_eq!(prepared_source.instruction_address(), ENTRY_ADDRESS);
}

#[test]
fn prepared_direct_memory_poll_tail_can_continue_from_current_tail_pc_without_relookup() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const COMPARE_ADDRESS: u32 = ENTRY_ADDRESS + 2;
    const TERMINAL_BRANCH_ADDRESS: u32 = ENTRY_ADDRESS + 4;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x28A1u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::direct_read(3, 0, 2, 0),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 4),
                0xD1FC,
                u64::from(ENTRY_ADDRESS + 10),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        COMPARE_ADDRESS,
        ArmExecutionMode::Thumb,
        1,
    )]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, COMPARE_ADDRESS);
    write_halfword(&mut machine, LOAD_BASE_ADDRESS, 0x0000);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x00A1)?;
            register_file.write_register(3, LOAD_BASE_ADDRESS)
        })
        .unwrap();
    let compare_source = prepared_static_block_entry_source_for_execution_address(&machine, COMPARE_ADDRESS, ArmExecutionMode::Thumb);
    let suppression_source = GbaMachineArm7tdmiPreparedRuntimeSuppressionSource::new(
        GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::PreparedBackendDeclined,
        GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload,
    );
    for _ in 0..8 {
        machine.record_prepared_static_entry_runtime_reject_for_source_with_suppression_source(compare_source, 64, suppression_source);
    }
    let instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();
    let GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(tail_source) = instruction_source else {
        panic!("expected prepared direct-memory poll tail source");
    };

    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, TERMINAL_BRANCH_ADDRESS);
    let continued_tail_source = tail_source
        .continuation_for_current_execution(&machine)
        .unwrap()
        .expect("expected current terminal branch PC to stay inside the proven poll-tail artifact");

    assert_eq!(continued_tail_source.instruction_address(), TERMINAL_BRANCH_ADDRESS);
    assert_eq!(continued_tail_source.execution_mode(), ArmExecutionMode::Thumb);
}

#[test]
fn prepared_direct_memory_poll_tail_does_not_reopen_loop_head_as_tail_continuation() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const COMPARE_ADDRESS: u32 = ENTRY_ADDRESS + 2;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x28A1u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::direct_read(3, 0, 2, 0),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 4),
                0xD1FC,
                u64::from(ENTRY_ADDRESS + 10),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        COMPARE_ADDRESS,
        ArmExecutionMode::Thumb,
        1,
    )]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, COMPARE_ADDRESS);
    write_halfword(&mut machine, LOAD_BASE_ADDRESS, 0x0000);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x00A1)?;
            register_file.write_register(3, LOAD_BASE_ADDRESS)
        })
        .unwrap();
    let compare_source = prepared_static_block_entry_source_for_execution_address(&machine, COMPARE_ADDRESS, ArmExecutionMode::Thumb);
    let suppression_source = GbaMachineArm7tdmiPreparedRuntimeSuppressionSource::new(
        GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::PreparedBackendDeclined,
        GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload,
    );
    for _ in 0..8 {
        machine.record_prepared_static_entry_runtime_reject_for_source_with_suppression_source(compare_source, 64, suppression_source);
    }
    let instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();
    let GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(tail_source) = instruction_source else {
        panic!("expected prepared direct-memory poll tail source");
    };

    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    assert!(
        tail_source
            .continuation_for_current_execution(&machine)
            .unwrap()
            .is_none(),
        "loop head admission needs an entry-owned source, not a tail continuation"
    );
}

#[test]
fn prepared_direct_memory_poll_compare_tail_recovers_when_head_is_runtime_guard_suppressed() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const COMPARE_ADDRESS: u32 = ENTRY_ADDRESS + 2;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x28A1u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::direct_read(3, 0, 2, 0),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 4),
                0xD1FC,
                u64::from(ENTRY_ADDRESS + 10),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        COMPARE_ADDRESS,
        ArmExecutionMode::Thumb,
        1,
    )]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, COMPARE_ADDRESS);
    write_halfword(&mut machine, LOAD_BASE_ADDRESS, 0x0000);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x00A1)?;
            register_file.write_register(3, LOAD_BASE_ADDRESS)
        })
        .unwrap();
    let head_source = prepared_static_block_entry_source_for_execution_address(&machine, ENTRY_ADDRESS, ArmExecutionMode::Thumb);
    let compare_source = prepared_static_block_entry_source_for_execution_address(&machine, COMPARE_ADDRESS, ArmExecutionMode::Thumb);
    let head_suppression_source = GbaMachineArm7tdmiPreparedRuntimeSuppressionSource::new(
        GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::RuntimeGuard,
        GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory,
    );
    let compare_suppression_source = GbaMachineArm7tdmiPreparedRuntimeSuppressionSource::new(
        GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::PreparedBackendDeclined,
        GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload,
    );
    for _ in 0..8 {
        machine.record_prepared_static_entry_runtime_reject_for_source_with_suppression_source(head_source, 64, head_suppression_source);
        machine.record_prepared_static_entry_runtime_reject_for_source_with_suppression_source(compare_source, 64, compare_suppression_source);
    }
    assert!(machine.prepared_static_runtime_is_suppressed_for_execution_address(ENTRY_ADDRESS, ArmExecutionMode::Thumb));
    assert!(machine.prepared_static_runtime_is_suppressed_for_execution_address(COMPARE_ADDRESS, ArmExecutionMode::Thumb));

    let instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();
    assert!(matches!(
        instruction_source,
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(_)
    ));
}

#[test]
fn prepared_static_or_standard_source_recovers_suppressed_poll_tail() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const COMPARE_ADDRESS: u32 = ENTRY_ADDRESS + 2;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x28A1u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::direct_read(3, 0, 2, 0),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 4),
                0xD1FC,
                u64::from(ENTRY_ADDRESS + 10),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        COMPARE_ADDRESS,
        ArmExecutionMode::Thumb,
        1,
    )]);
    let compare_source = prepared_static_block_entry_source_for_execution_address(&machine, COMPARE_ADDRESS, ArmExecutionMode::Thumb);
    let suppression_source = GbaMachineArm7tdmiPreparedRuntimeSuppressionSource::new(
        GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::PreparedBackendDeclined,
        GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload,
    );
    for _ in 0..8 {
        machine.record_prepared_static_entry_runtime_reject_for_source_with_suppression_source(compare_source, 64, suppression_source);
    }

    let instruction_source = super::prepared_static_or_standard_instruction_execution_source_for_standard_execution_source(
        &mut machine,
        GbaMachineArm7tdmiStandardExecutionSource::new(COMPARE_ADDRESS, ArmExecutionMode::Thumb),
    );
    assert!(matches!(
        instruction_source,
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(_)
    ));
}

#[test]
fn active_tail_pending_prepared_source_matches_direct_memory_poll_tail() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const COMPARE_ADDRESS: u32 = ENTRY_ADDRESS + 2;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x28A1u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .stage_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
            GbaMachineArm7tdmiRomBlockWarmupCandidate::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 3).with_memory_effect_start(),
        )
        .unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::direct_read(3, 0, 2, 0),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 4),
                0xD1FC,
                u64::from(ENTRY_ADDRESS + 10),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        COMPARE_ADDRESS,
        ArmExecutionMode::Thumb,
        1,
    )]);
    let compare_source = prepared_static_block_entry_source_for_execution_address(&machine, COMPARE_ADDRESS, ArmExecutionMode::Thumb);
    let suppression_source = GbaMachineArm7tdmiPreparedRuntimeSuppressionSource::new(
        GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::PreparedBackendDeclined,
        GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload,
    );
    for _ in 0..8 {
        machine.record_prepared_static_entry_runtime_reject_for_source_with_suppression_source(compare_source, 64, suppression_source);
    }
    let instruction_source = super::prepared_static_or_standard_instruction_execution_source_for_standard_execution_source(
        &mut machine,
        GbaMachineArm7tdmiStandardExecutionSource::new(COMPARE_ADDRESS, ArmExecutionMode::Thumb),
    );
    assert!(matches!(
        instruction_source,
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(_)
    ));

    machine.clear_active_arm7tdmi_block_cursor();
    let active_tail_cursor = machine
        .activate_arm7tdmi_block_tail_cursor_for_execution(ArmExecutionMode::Thumb, ENTRY_ADDRESS)
        .unwrap()
        .expect("expected active tail cursor for poll head")
        .trusted_next_tail_cursor_after_one_op()
        .expect("expected trusted compare tail cursor");

    assert!(super::prepared_static_instruction_execution_source_matches_active_tail_cursor(
        instruction_source,
        &active_tail_cursor,
    ));
}

#[test]
fn prepared_direct_memory_singleton_carries_self_loop_successor_source() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x28A1u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::direct_read(3, 0, 0, 0),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 4),
                0xD1FC,
                u64::from(ENTRY_ADDRESS + 10),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_halfword(&mut machine, LOAD_BASE_ADDRESS, 0x0000);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(3, LOAD_BASE_ADDRESS))
        .unwrap();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let run_contract = super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::from_prepared_static_source_after_entry_source_guard(
        &mut machine,
        prepared_static_source,
        ArenaHandle::dummy(),
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(512),
    )
    .expect("expected direct-memory entry run contract");
    assert!(matches!(
        run_contract,
        super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::DirectMemoryEntry(_)
    ));
    let super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::DirectMemoryEntry(direct_memory_run_contract) = &run_contract else {
        panic!("expected direct-memory entry run contract");
    };
    assert!(direct_memory_run_contract.has_cached_payload_handle());
    assert!(!direct_memory_run_contract.has_uncached_inline_payload());

    let prepared_run_step = super::execute_prepared_static_foreground_execution_block_run_after_entry_source_guard(&mut machine, &run_contract)
        .unwrap()
        .expect("expected direct-memory entry self-loop to execute");

    assert!(
        prepared_run_step
            .active_block_tail_run_step()
            .executed_instruction_count()
            > 2
    );
    let successor_source = prepared_run_step
        .trusted_static_exit()
        .and_then(|trusted_static_exit| trusted_static_exit.successor_source())
        .expect("expected direct-memory self-loop to carry its prepared entry successor");
    assert_eq!(successor_source.instruction_address(), ENTRY_ADDRESS);
    assert_eq!(successor_source.execution_mode(), ArmExecutionMode::Thumb);
}

#[test]
fn prepared_direct_memory_entry_carries_fallthrough_successor_source_without_span_dispatch() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const SUCCESSOR_ADDRESS: u32 = ENTRY_ADDRESS + 2;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_read(3, 0, 0, 0),
        ),
    ]);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        SUCCESSOR_ADDRESS,
        ArmExecutionMode::Thumb,
        1,
    )]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_halfword(&mut machine, LOAD_BASE_ADDRESS, 0x0000);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(3, LOAD_BASE_ADDRESS))
        .unwrap();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    assert!(prepared_static_source.can_extend_span());
    let run_contract = super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::from_prepared_static_source_after_entry_source_guard(
        &mut machine,
        prepared_static_source,
        ArenaHandle::dummy(),
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(64),
    )
    .expect("expected direct-memory entry run contract");
    assert!(matches!(
        run_contract,
        super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::DirectMemoryEntry(_)
    ));
    let super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::DirectMemoryEntry(direct_memory_run_contract) = &run_contract else {
        panic!("expected direct-memory entry run contract");
    };
    assert!(direct_memory_run_contract.has_cached_payload_handle());
    assert!(!direct_memory_run_contract.has_uncached_inline_payload());

    let prepared_run_step = super::execute_prepared_static_foreground_execution_block_run_after_entry_source_guard(&mut machine, &run_contract)
        .unwrap()
        .expect("expected direct-memory entry to execute");

    assert_eq!(
        prepared_run_step
            .active_block_tail_run_step()
            .executed_instruction_count(),
        1
    );
    let successor_source = prepared_run_step
        .trusted_static_exit()
        .and_then(|trusted_static_exit| trusted_static_exit.successor_source())
        .expect("expected direct-memory fallthrough to carry its prepared successor");
    assert_eq!(successor_source.instruction_address(), SUCCESSOR_ADDRESS);
    assert_eq!(successor_source.execution_mode(), ArmExecutionMode::Thumb);
}

#[test]
fn prepared_direct_memory_trusted_successor_reopens_stale_unprofitable_span() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const SUCCESSOR_ADDRESS: u32 = ENTRY_ADDRESS + 2;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
    for instruction_offset in (2..10).step_by(2) {
        rom_bytes[instruction_offset..instruction_offset + 2].copy_from_slice(&0x1C00u16.to_le_bytes());
    }
    rom_bytes[10..12].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_read(3, 0, 0, 0),
        ),
    ]);
    machine.import_static_arm7tdmi_prepared_register_entries(&[
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new(SUCCESSOR_ADDRESS, ArmExecutionMode::Thumb, 1),
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new(SUCCESSOR_ADDRESS + 2, ArmExecutionMode::Thumb, 3),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_halfword(&mut machine, LOAD_BASE_ADDRESS, 0x0000);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(3, LOAD_BASE_ADDRESS))
        .unwrap();

    let successor_source = prepared_static_block_entry_source_for_execution_address(&machine, SUCCESSOR_ADDRESS, ArmExecutionMode::Thumb);
    assert!(successor_source.can_extend_span());
    let suppression_source = GbaMachineArm7tdmiPreparedRuntimeSuppressionSource::new(
        GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::PreparedBackendDeclined,
        GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload,
    );
    for _ in 0..8 {
        machine.record_prepared_static_entry_runtime_reject_for_source_with_suppression_source(successor_source, 64, suppression_source);
    }
    assert!(machine.prepared_static_runtime_is_suppressed_for_execution_address(SUCCESSOR_ADDRESS, ArmExecutionMode::Thumb));

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let run_contract = super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::from_prepared_static_source_after_entry_source_guard(
        &mut machine,
        prepared_static_source,
        ArenaHandle::dummy(),
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(64),
    )
    .expect("expected direct-memory entry run contract");
    let prepared_run_step = super::execute_prepared_static_foreground_execution_block_run_after_entry_source_guard(&mut machine, &run_contract)
        .unwrap()
        .expect("expected direct-memory entry to execute");
    let trusted_static_exit = prepared_run_step
        .trusted_static_exit()
        .expect("expected direct-memory entry to carry trusted exit");

    let instruction_source = super::prepared_static_or_standard_instruction_execution_source_for_trusted_static_exit(&mut machine, trusted_static_exit)
        .expect("expected trusted successor source lookup");

    let GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(prepared_successor_source) = instruction_source else {
        panic!("expected trusted prepared successor source despite stale singleton suppression");
    };
    assert_eq!(prepared_successor_source.instruction_address(), SUCCESSOR_ADDRESS);
    assert!(prepared_successor_source.can_extend_span());
}

#[test]
fn prepared_direct_memory_trusted_successor_does_not_reopen_non_poll_runtime_guard() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const SUCCESSOR_ADDRESS: u32 = ENTRY_ADDRESS + 2;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x8859u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_read(3, 0, 0, 0),
        ),
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            SUCCESSOR_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_read(3, 1, 2, 0),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_halfword(&mut machine, LOAD_BASE_ADDRESS, 0x0000);
    write_halfword(&mut machine, LOAD_BASE_ADDRESS + 2, 0x0000);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(3, LOAD_BASE_ADDRESS))
        .unwrap();

    let successor_source = prepared_static_block_entry_source_for_execution_address(&machine, SUCCESSOR_ADDRESS, ArmExecutionMode::Thumb);
    assert_eq!(
        successor_source.entry_member().memory_entry_kind(),
        GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory
    );
    let suppression_source = GbaMachineArm7tdmiPreparedRuntimeSuppressionSource::new(
        GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::RuntimeGuard,
        GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory,
    );
    for _ in 0..8 {
        machine.record_prepared_static_entry_runtime_reject_for_source_with_suppression_source(successor_source, 64, suppression_source);
    }
    assert!(machine.prepared_static_runtime_is_suppressed_for_execution_address(SUCCESSOR_ADDRESS, ArmExecutionMode::Thumb));

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let run_contract = super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::from_prepared_static_source_after_entry_source_guard(
        &mut machine,
        prepared_static_source,
        ArenaHandle::dummy(),
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(64),
    )
    .expect("expected direct-memory entry run contract");
    let prepared_run_step = super::execute_prepared_static_foreground_execution_block_run_after_entry_source_guard(&mut machine, &run_contract)
        .unwrap()
        .expect("expected direct-memory entry to execute");
    let trusted_static_exit = prepared_run_step
        .trusted_static_exit()
        .expect("expected direct-memory entry to carry trusted exit");

    let instruction_source = super::prepared_static_or_standard_instruction_execution_source_for_trusted_static_exit(&mut machine, trusted_static_exit)
        .expect("expected trusted successor source lookup");

    assert!(
        matches!(
            instruction_source,
            GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(standard_source)
                if standard_source.instruction_address() == SUCCESSOR_ADDRESS && standard_source.execution_mode() == ArmExecutionMode::Thumb
        ),
        "non-poll DirectMemory RuntimeGuard suppression should stay fenced after trusted successor handoff"
    );
}

#[test]
fn prepared_direct_memory_partial_run_carries_linear_successor_source() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const SUCCESSOR_ADDRESS: u32 = ENTRY_ADDRESS + 2;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;

    fn build_machine() -> GbaMachine {
        let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
        rom_bytes[0..2].copy_from_slice(&0x6851u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
        let mut machine = GbaMachine::new().unwrap();
        machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        machine.set_execution_diagnostics_enabled(false);
        let block_memory_entries = [
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
                ENTRY_ADDRESS,
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
                1,
                EffectGraphMemoryEffectLayout::direct_read(2, 1, 4, 4),
                EffectGraphPreparedExitContract::unconditional_branch(u64::from(SUCCESSOR_ADDRESS), 0xE7FE, u64::from(SUCCESSOR_ADDRESS + 4)),
            ),
        ];
        let control_entries = [
            GbaMachineArm7tdmiPreparedControlEntryImport::new_terminal_branch(
                SUCCESSOR_ADDRESS,
                ArmExecutionMode::Thumb,
                1,
                EffectGraphPreparedExitContract::unconditional_branch(u64::from(SUCCESSOR_ADDRESS), 0xE7FE, u64::from(SUCCESSOR_ADDRESS + 4)),
            ),
        ];
        let payload_imports = machine.build_static_arm7tdmi_prepared_payload_imports(&[], &block_memory_entries, &control_entries);
        machine.import_static_arm7tdmi_prepared_payloads(&payload_imports);
        initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
        write_word(&mut machine, LOAD_BASE_ADDRESS + 4, 0x1111_2222);
        machine
            .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, LOAD_BASE_ADDRESS))
            .unwrap();
        machine
    }

    let mut full_budget_machine = build_machine();
    let full_budget_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut full_budget_machine);
    let full_budget_contract =
        super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::from_prepared_static_source_after_entry_source_guard(
            &mut full_budget_machine,
            full_budget_static_source,
            ArenaHandle::dummy(),
            GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(64),
        )
        .expect("expected full-budget direct-memory entry run contract");
    let full_budget_run_step =
        super::execute_prepared_static_foreground_execution_block_run_after_entry_source_guard(&mut full_budget_machine, &full_budget_contract)
            .unwrap()
            .expect("expected full-budget direct-memory entry to execute");
    assert_eq!(
        full_budget_run_step
            .active_block_tail_run_step()
            .executed_instruction_count(),
        2
    );

    let mut prefix_run = None;
    for cycle_budget in 1..full_budget_run_step.active_block_tail_run_step().cycle_count() {
        let mut prefix_budget_machine = build_machine();
        let prefix_budget_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut prefix_budget_machine);
        let Some(prefix_budget_contract) =
            super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::from_prepared_static_source_after_entry_source_guard(
                &mut prefix_budget_machine,
                prefix_budget_static_source,
                ArenaHandle::dummy(),
                GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(cycle_budget),
            )
        else {
            continue;
        };
        let Some(prefix_run_step) =
            super::execute_prepared_static_foreground_execution_block_run_after_entry_source_guard(&mut prefix_budget_machine, &prefix_budget_contract)
                .unwrap()
        else {
            continue;
        };
        if prefix_run_step
            .active_block_tail_run_step()
            .executed_instruction_count()
            == 1
        {
            prefix_run = Some((prefix_budget_machine, prefix_run_step));
            break;
        }
    }

    let (prefix_budget_machine, prefix_run_step) = prefix_run.expect("expected a budget that commits one direct-memory op");
    let current_execution_source = prefix_budget_machine
        .standard_arm7tdmi_execution_source_for_current_execution()
        .expect("expected current execution source");
    assert_eq!(current_execution_source.instruction_address(), SUCCESSOR_ADDRESS);
    assert!(
        !prefix_budget_machine
            .execution_block_handle_for_execution_address(SUCCESSOR_ADDRESS, ArmExecutionMode::Thumb)
            .is_dummy()
    );
    let successor_source = prefix_run_step
        .trusted_static_exit()
        .and_then(|trusted_static_exit| trusted_static_exit.successor_source())
        .expect("expected partial direct-memory run to carry the prepared suffix source");
    assert_eq!(successor_source.instruction_address(), SUCCESSOR_ADDRESS);
    assert_eq!(successor_source.execution_mode(), ArmExecutionMode::Thumb);
}

#[test]
fn prepared_direct_memory_entry_executes_thumb_dma_control_poll_terminal_branch() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let dma3_control_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_DMA3CNT_HI_OFFSET);
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8810u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x4008u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x2800u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0xD1FBu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            3,
            EffectGraphMemoryEffectLayout::direct_read(2, 0, 2, 0),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 6),
                0xD1FB,
                u64::from(ENTRY_ADDRESS + 12),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_halfword(&mut machine, dma3_control_address, 0);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, 0x8000)?;
            register_file.write_register(2, dma3_control_address)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared direct-memory DMA control poll run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 12
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 4);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_thumb_ime_poll_terminal_branch() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let ime_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET);
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8810u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x4008u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x2800u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0xD1FBu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            3,
            EffectGraphMemoryEffectLayout::direct_read(2, 0, 2, 0),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 6),
                0xD1FB,
                u64::from(ENTRY_ADDRESS + 12),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_halfword(&mut machine, ime_address, 0);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, 0x0001)?;
            register_file.write_register(2, ime_address)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared direct-memory IME poll run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 4);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 12
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 4);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_direct_memory_entry_executes_terminal_thumb_unconditional_branch_exit() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x2101u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x8810u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x4301u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0xE7FCu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            3,
            EffectGraphMemoryEffectLayout::direct_read(2, 0, 2, 0),
            EffectGraphPreparedExitContract::unconditional_branch(u64::from(ENTRY_ADDRESS + 6), 0xE7FC, u64::from(ENTRY_ADDRESS + 6)),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_halfword(&mut machine, LOAD_BASE_ADDRESS, 0);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, LOAD_BASE_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected composed prepared direct-memory unconditional branch run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 6
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 4);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_dense_memory_entry_executes_imported_bulk_fill_plan() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6011u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x6051u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    let bulk_plan = build_test_thumb_bulk_fill_plan(ENTRY_ADDRESS);
    assert_eq!(bulk_plan.kind(), EffectGraphBulkMemoryPlanKind::Fill);
    machine.import_static_arm7tdmi_bulk_memory_plans(&[GbaMachineArm7tdmiBulkMemoryPlanImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        bulk_plan,
    )]);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_dense_memory(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 2),
    ]);
    assert_eq!(
        machine.static_arm7tdmi_bulk_memory_plan_for_execution_address(ENTRY_ADDRESS, ArmExecutionMode::Thumb),
        bulk_plan
    );
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, 0x1122_3344)?;
            register_file.write_register(2, STORE_BASE_ADDRESS)
        })
        .unwrap();
    assert!(matches!(
        machine.guard_active_tail_bulk_memory_plan(bulk_plan),
        GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Pass(_)
    ));
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_execution_address(&machine, ENTRY_ADDRESS, ArmExecutionMode::Thumb);
    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 64)
        .unwrap()
        .expect("expected prepared dense memory run to execute through the bulk plan");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(read_word(&machine, STORE_BASE_ADDRESS), 0x1122_3344);
    assert_eq!(read_word(&machine, STORE_BASE_ADDRESS + 4), 0x1122_3344);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 8
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(counters.prepared_effect_block_payload_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_transfer_byte_count(), 8);
    assert_eq!(counters.prepared_effect_block_payload_fill_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_fill_transfer_byte_count(), 8);
    assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_fill_count(), 1);
    assert_eq!(
        counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_transfer_byte_count(),
        8
    );
}

#[test]
fn prepared_dense_memory_span_run_executes_imported_bulk_fill_plan() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6011u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x6051u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    let bulk_plan = build_test_thumb_bulk_fill_plan(ENTRY_ADDRESS);
    machine.import_static_arm7tdmi_bulk_memory_plans(&[GbaMachineArm7tdmiBulkMemoryPlanImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        bulk_plan,
    )]);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_dense_memory(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 2),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, 0x1122_3344)?;
            register_file.write_register(2, STORE_BASE_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_execution_address(&machine, ENTRY_ADDRESS, ArmExecutionMode::Thumb);
    let span_run_contract = super::prepared_static_execution_block_span_run_contract_for_source(
        &machine,
        prepared_static_source,
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(64),
    )
    .expect("expected dense prepared static span run contract");
    assert_eq!(span_run_contract.span().count(), 1);
    assert_eq!(
        span_run_contract.backend_choice(),
        GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice::DenseMemorySerial
    );
    machine.clear_static_arm7tdmi_bulk_memory_plan_lookup_for_test(ArmExecutionMode::Thumb);

    let prepared_run_step = super::execute_prepared_static_execution_block_span_run(&mut machine, span_run_contract)
        .unwrap()
        .expect("expected prepared dense memory span to execute through the bulk plan");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(read_word(&machine, STORE_BASE_ADDRESS), 0x1122_3344);
    assert_eq!(read_word(&machine, STORE_BASE_ADDRESS + 4), 0x1122_3344);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 8
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(counters.prepared_effect_block_payload_fill_count(), 1);
    assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_fill_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_instruction_count(), 2);
    assert_eq!(counters.prepared_static_execution_block_span_block_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_foreground_span_route_uses_cached_payload_when_caller_handle_is_dummy() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6011u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x6051u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    let bulk_plan = build_test_thumb_bulk_fill_plan(ENTRY_ADDRESS);
    machine.import_static_arm7tdmi_bulk_memory_plans(&[GbaMachineArm7tdmiBulkMemoryPlanImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        bulk_plan,
    )]);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_dense_memory(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 2),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, 0x1122_3344)?;
            register_file.write_register(2, STORE_BASE_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_execution_address(&machine, ENTRY_ADDRESS, ArmExecutionMode::Thumb);
    let run_contract = super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::from_prepared_static_source_after_entry_source_guard(
        &machine,
        prepared_static_source,
        ArenaHandle::dummy(),
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(64),
    )
    .expect("expected dense prepared foreground span contract from cached source payload");
    let super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::Span(span_run_contract) = &run_contract else {
        panic!("expected foreground Span route");
    };
    assert_eq!(span_run_contract.span().count(), 1);
    assert_eq!(
        span_run_contract.backend_choice(),
        GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice::DenseMemorySerial
    );
    machine.clear_static_arm7tdmi_bulk_memory_plan_lookup_for_test(ArmExecutionMode::Thumb);

    let prepared_run_step = super::execute_prepared_static_foreground_execution_block_run_after_entry_source_guard(&mut machine, &run_contract)
        .unwrap()
        .expect("expected foreground dense span to execute through the cached source payload")
        .into_active_block_tail_run_step();

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(read_word(&machine, STORE_BASE_ADDRESS), 0x1122_3344);
    assert_eq!(read_word(&machine, STORE_BASE_ADDRESS + 4), 0x1122_3344);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_fill_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
}

#[test]
fn prepared_dense_memory_shared_image_span_run_uses_local_bulk_plan_handle() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6011u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x6051u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let bulk_plan = build_test_thumb_bulk_fill_plan(ENTRY_ADDRESS);
    let dense_memory_entries = [GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_dense_memory(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 2)];

    let mut source_machine = GbaMachine::new().unwrap();
    source_machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    source_machine.import_static_arm7tdmi_bulk_memory_plans(&[
        GbaMachineArm7tdmiBulkMemoryPlanImport::new(ENTRY_ADDRESS + 0x100, ArmExecutionMode::Thumb, bulk_plan),
        GbaMachineArm7tdmiBulkMemoryPlanImport::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, bulk_plan),
    ]);
    let payload_imports = source_machine.build_static_arm7tdmi_prepared_payload_imports(&[], &dense_memory_entries, &[]);
    let payload_import_summary = payload_imports.summary();
    let imported_image = GbaMachine::build_static_arm7tdmi_imported_prepared_image_from_payload_batch_groups_with_identity(
        [GbaMachineArm7tdmiPreparedPayloadImportBatchGroup::new(
            vec![payload_imports],
            1,
        )],
        payload_import_summary,
        source_machine.static_arm7tdmi_prepared_image_identity(),
    );

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_bulk_memory_plans(&[GbaMachineArm7tdmiBulkMemoryPlanImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        bulk_plan,
    )]);
    assert!(machine.install_static_arm7tdmi_imported_prepared_image(imported_image));
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, 0x1122_3344)?;
            register_file.write_register(2, STORE_BASE_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_execution_address(&machine, ENTRY_ADDRESS, ArmExecutionMode::Thumb);
    let span_run_contract = super::prepared_static_execution_block_span_run_contract_for_source(
        &machine,
        prepared_static_source,
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(64),
    )
    .expect("expected dense prepared shared-image static span run contract");
    assert_eq!(
        span_run_contract.backend_choice(),
        GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice::DenseMemorySerial
    );
    machine.clear_static_arm7tdmi_bulk_memory_plan_lookup_for_test(ArmExecutionMode::Thumb);

    let prepared_run_step = super::execute_prepared_static_execution_block_span_run(&mut machine, span_run_contract)
        .unwrap()
        .expect("expected prepared shared-image dense memory span to execute through the local bulk plan handle");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(read_word(&machine, STORE_BASE_ADDRESS), 0x1122_3344);
    assert_eq!(read_word(&machine, STORE_BASE_ADDRESS + 4), 0x1122_3344);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_fill_count(), 1);
    assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_fill_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_dense_memory_span_run_executes_adjacent_bulk_fill_members() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6011u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x6051u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x6091u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x60D1u16.to_le_bytes());
    rom_bytes[8..10].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_bulk_memory_plans(&[
        GbaMachineArm7tdmiBulkMemoryPlanImport::new(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            build_test_thumb_bulk_fill_plan_with_destination_start_offset(ENTRY_ADDRESS, 0),
        ),
        GbaMachineArm7tdmiBulkMemoryPlanImport::new(
            ENTRY_ADDRESS + 4,
            ArmExecutionMode::Thumb,
            build_test_thumb_bulk_fill_plan_with_destination_start_offset(ENTRY_ADDRESS + 4, 8),
        ),
    ]);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_dense_memory(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 2),
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_dense_memory(ENTRY_ADDRESS + 4, ArmExecutionMode::Thumb, 2),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, 0x5566_7788)?;
            register_file.write_register(2, STORE_BASE_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_execution_address(&machine, ENTRY_ADDRESS, ArmExecutionMode::Thumb);
    let span_run_contract = super::prepared_static_execution_block_span_run_contract_for_source(
        &machine,
        prepared_static_source,
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(128),
    )
    .expect("expected dense prepared static span run contract");
    assert_eq!(span_run_contract.span().count(), 2);
    assert_eq!(
        span_run_contract.backend_choice(),
        GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice::DenseMemorySerial
    );

    let prepared_run_step = super::execute_prepared_static_execution_block_span_run(&mut machine, span_run_contract)
        .unwrap()
        .expect("expected prepared dense memory span to execute adjacent bulk members");

    assert_eq!(prepared_run_step.executed_instruction_count(), 4);
    assert_eq!(read_word(&machine, STORE_BASE_ADDRESS), 0x5566_7788);
    assert_eq!(read_word(&machine, STORE_BASE_ADDRESS + 4), 0x5566_7788);
    assert_eq!(read_word(&machine, STORE_BASE_ADDRESS + 8), 0x5566_7788);
    assert_eq!(read_word(&machine, STORE_BASE_ADDRESS + 12), 0x5566_7788);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 12
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 4);
    assert_eq!(counters.prepared_effect_block_payload_fill_count(), 1);
    assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_fill_count(), 2);
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_instruction_count(), 4);
    assert_eq!(counters.prepared_static_execution_block_span_block_count(), 2);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_dense_memory_span_run_executes_adjacent_bulk_copy_members_as_one_payload() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const SOURCE_ADDRESS: u32 = 0x0200_1000;
    const DESTINATION_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6811u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x6019u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x6851u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x6059u16.to_le_bytes());
    rom_bytes[8..10].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_bulk_memory_plans(&[
        GbaMachineArm7tdmiBulkMemoryPlanImport::new(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            build_test_thumb_bulk_copy_plan_with_offsets(ENTRY_ADDRESS, 0, 0),
        ),
        GbaMachineArm7tdmiBulkMemoryPlanImport::new(
            ENTRY_ADDRESS + 4,
            ArmExecutionMode::Thumb,
            build_test_thumb_bulk_copy_plan_with_offsets(ENTRY_ADDRESS + 4, 4, 4),
        ),
    ]);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_dense_memory(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 2),
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_dense_memory(ENTRY_ADDRESS + 4, ArmExecutionMode::Thumb, 2),
    ]);
    write_word(&mut machine, SOURCE_ADDRESS, 0x1122_3344);
    write_word(&mut machine, SOURCE_ADDRESS + 4, 0x5566_7788);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(2, SOURCE_ADDRESS)?;
            register_file.write_register(3, DESTINATION_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_execution_address(&machine, ENTRY_ADDRESS, ArmExecutionMode::Thumb);
    let span_run_contract = super::prepared_static_execution_block_span_run_contract_for_source(
        &machine,
        prepared_static_source,
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(128),
    )
    .expect("expected dense prepared static span run contract");
    assert_eq!(span_run_contract.span().count(), 2);
    assert_eq!(
        span_run_contract.backend_choice(),
        GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice::DenseMemorySerial
    );

    let prepared_run_step = super::execute_prepared_static_execution_block_span_run(&mut machine, span_run_contract)
        .unwrap()
        .expect("expected prepared dense memory span to execute adjacent bulk copy members");

    assert_eq!(prepared_run_step.executed_instruction_count(), 4);
    assert_eq!(read_word(&machine, DESTINATION_ADDRESS), 0x1122_3344);
    assert_eq!(read_word(&machine, DESTINATION_ADDRESS + 4), 0x5566_7788);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x5566_7788);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 12
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 4);
    assert_eq!(counters.prepared_effect_block_payload_copy_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_copy_transfer_byte_count(), 8);
    assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_copy_count(), 2);
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_instruction_count(), 4);
    assert_eq!(counters.prepared_static_execution_block_span_block_count(), 2);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_dense_memory_entry_executes_imported_bulk_copy_plan() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const SOURCE_ADDRESS: u32 = 0x0200_1000;
    const DESTINATION_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6811u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x6019u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    let bulk_plan = build_test_thumb_bulk_copy_plan(ENTRY_ADDRESS);
    assert_eq!(bulk_plan.kind(), EffectGraphBulkMemoryPlanKind::Copy);
    machine.import_static_arm7tdmi_bulk_memory_plans(&[GbaMachineArm7tdmiBulkMemoryPlanImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        bulk_plan,
    )]);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_dense_memory(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 2),
    ]);
    write_word(&mut machine, SOURCE_ADDRESS, 0x1122_3344);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(2, SOURCE_ADDRESS)?;
            register_file.write_register(3, DESTINATION_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_execution_address(&machine, ENTRY_ADDRESS, ArmExecutionMode::Thumb);
    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 64)
        .unwrap()
        .expect("expected prepared dense memory run to execute through the copy plan");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(read_word(&machine, DESTINATION_ADDRESS), 0x1122_3344);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x1122_3344);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 8
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(counters.prepared_effect_block_payload_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_transfer_byte_count(), 4);
    assert_eq!(counters.prepared_effect_block_payload_copy_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_copy_transfer_byte_count(), 4);
    assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_copy_count(), 1);
}

#[test]
fn prepared_arm_dense_memory_entry_executes_imported_bulk_fill_plan() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..4].copy_from_slice(&0xE582_1000u32.to_le_bytes());
    rom_bytes[4..8].copy_from_slice(&0xE582_1004u32.to_le_bytes());
    rom_bytes[8..12].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    let bulk_plan = build_test_arm_bulk_fill_plan(ENTRY_ADDRESS);
    assert_eq!(bulk_plan.kind(), EffectGraphBulkMemoryPlanKind::Fill);
    machine.import_static_arm7tdmi_bulk_memory_plans(&[GbaMachineArm7tdmiBulkMemoryPlanImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Arm,
        bulk_plan,
    )]);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_dense_memory(ENTRY_ADDRESS, ArmExecutionMode::Arm, 2),
    ]);
    assert_eq!(
        machine.static_arm7tdmi_bulk_memory_plan_for_execution_address(ENTRY_ADDRESS, ArmExecutionMode::Arm),
        bulk_plan
    );
    initialize_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, 0x1122_3344)?;
            register_file.write_register(2, STORE_BASE_ADDRESS)
        })
        .unwrap();
    assert!(matches!(
        machine.guard_active_tail_bulk_memory_plan(bulk_plan),
        GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Pass(_)
    ));
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_execution_address(&machine, ENTRY_ADDRESS, ArmExecutionMode::Arm);
    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 64)
        .unwrap()
        .expect("expected prepared ARM dense memory run to execute through the bulk plan");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(read_word(&machine, STORE_BASE_ADDRESS), 0x1122_3344);
    assert_eq!(read_word(&machine, STORE_BASE_ADDRESS + 4), 0x1122_3344);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 16
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(counters.prepared_effect_block_payload_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_transfer_byte_count(), 8);
    assert_eq!(counters.prepared_effect_block_payload_fill_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_fill_transfer_byte_count(), 8);
    assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_fill_count(), 1);
    assert_eq!(
        counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_transfer_byte_count(),
        8
    );
}

#[test]
fn prepared_arm_dense_memory_entry_executes_imported_bulk_copy_plan() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const SOURCE_ADDRESS: u32 = 0x0200_1000;
    const DESTINATION_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..4].copy_from_slice(&0xE592_1000u32.to_le_bytes());
    rom_bytes[4..8].copy_from_slice(&0xE583_1000u32.to_le_bytes());
    rom_bytes[8..12].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    let bulk_plan = build_test_arm_bulk_copy_plan(ENTRY_ADDRESS);
    assert_eq!(bulk_plan.kind(), EffectGraphBulkMemoryPlanKind::Copy);
    machine.import_static_arm7tdmi_bulk_memory_plans(&[GbaMachineArm7tdmiBulkMemoryPlanImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Arm,
        bulk_plan,
    )]);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_dense_memory(ENTRY_ADDRESS, ArmExecutionMode::Arm, 2),
    ]);
    write_word(&mut machine, SOURCE_ADDRESS, 0x1122_3344);
    initialize_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(2, SOURCE_ADDRESS)?;
            register_file.write_register(3, DESTINATION_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_execution_address(&machine, ENTRY_ADDRESS, ArmExecutionMode::Arm);
    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 64)
        .unwrap()
        .expect("expected prepared ARM dense memory run to execute through the copy plan");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(read_word(&machine, DESTINATION_ADDRESS), 0x1122_3344);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x1122_3344);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 16
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(counters.prepared_effect_block_payload_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_transfer_byte_count(), 4);
    assert_eq!(counters.prepared_effect_block_payload_copy_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_copy_transfer_byte_count(), 4);
    assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_copy_count(), 1);
}

#[test]
fn prepared_dense_memory_entry_executes_table_init_from_imported_layout() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6051u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x6093u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory,
            2,
            EffectGraphMemoryEffectLayout::table_init(2, (1u16 << 1) | (1u16 << 3), 1 | (3 << 4), 4, 2, 4),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, 0x1122_3344)?;
            register_file.write_register(2, STORE_ADDRESS)?;
            register_file.write_register(3, 0x5566_7788)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_execution_address(&machine, ENTRY_ADDRESS, ArmExecutionMode::Thumb);
    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 64)
        .unwrap()
        .expect("expected prepared table-init layout run to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(read_word(&machine, STORE_ADDRESS + 4), 0x1122_3344);
    assert_eq!(read_word(&machine, STORE_ADDRESS + 8), 0x5566_7788);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(counters.prepared_effect_block_payload_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_transfer_byte_count(), 8);
    assert_eq!(counters.prepared_effect_block_payload_max_transfer_byte_count(), 8);
    assert_eq!(counters.prepared_effect_block_payload_table_init_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_table_init_transfer_byte_count(), 8);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_dense_memory_table_init_rejects_tight_cycle_budget_as_budget() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6051u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory,
            1,
            EffectGraphMemoryEffectLayout::table_init(2, 1u16 << 1, 1, 4, 1, 4),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, 0x1122_3344)?;
            register_file.write_register(2, STORE_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_execution_address(&machine, ENTRY_ADDRESS, ArmExecutionMode::Thumb);
    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, 1).unwrap();

    assert!(prepared_run_step.is_none());
    assert_eq!(read_word(&machine, STORE_ADDRESS), 0);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 1);
    assert_eq!(
        counters.prepared_effect_block_entry_fallback_reason_counts()[GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::CycleBudget.counter_index()],
        1
    );
    assert_eq!(
        counters.prepared_effect_block_entry_fallback_reason_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::CycleBudget.counter_index()]
            [GbaMachineArm7tdmiPreparedEffectBlockEntryClass::TableInit.index()],
        1
    );
}

#[test]
fn prepared_block_memory_entry_accepts_hot_thumb_store_multiple_shape() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xC101u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    let block_memory_entry_imports = [
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind(EffectGraphMemoryEffectKind::BlockWrite, 1, 1, 0, 4, 1),
        ),
    ];
    let payload_imports = machine.build_static_arm7tdmi_prepared_payload_imports(&[], &block_memory_entry_imports, &[]);
    machine.import_static_arm7tdmi_prepared_payloads(&payload_imports);
    machine.set_execution_diagnostics_enabled(false);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x1122_3344)?;
            register_file.write_register(1, STORE_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared hot store-multiple shape to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(read_word(&machine, STORE_ADDRESS), 0x1122_3344);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), STORE_ADDRESS + 4);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_byte_count(), 4);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_block_memory_entry_executes_hot_thumb_store_multiple_loop() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xC004u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x3904u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x4770u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    let block_memory_entry_imports = [
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            2,
            EffectGraphMemoryEffectLayout::block_memory_with_kind(EffectGraphMemoryEffectKind::BlockWrite, 0, 1u16 << 2, 2, 4, 1),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 4),
                0xD1FC,
                u64::from(ENTRY_ADDRESS + 10),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ];
    let payload_imports = machine.build_static_arm7tdmi_prepared_payload_imports(&[], &block_memory_entry_imports, &[]);
    machine.import_static_arm7tdmi_prepared_payloads(&payload_imports);
    machine.set_execution_diagnostics_enabled(false);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, STORE_ADDRESS)?;
            register_file.write_register(1, 12)?;
            register_file.write_register(2, 0x1122_3344)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 512)
        .unwrap()
        .expect("expected prepared hot store-multiple loop to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 9);
    assert_eq!(read_word(&machine, STORE_ADDRESS), 0x1122_3344);
    assert_eq!(read_word(&machine, STORE_ADDRESS + 4), 0x1122_3344);
    assert_eq!(read_word(&machine, STORE_ADDRESS + 8), 0x1122_3344);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), STORE_ADDRESS + 12);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 10
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_byte_count(), 12);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_block_memory_foreground_entry_routes_thumb_store_multiple_loop_directly() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xC004u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x3904u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x4770u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            2,
            EffectGraphMemoryEffectLayout::block_memory_with_kind(EffectGraphMemoryEffectKind::BlockWrite, 0, 1u16 << 2, 2, 4, 1),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 4),
                0xD1FC,
                u64::from(ENTRY_ADDRESS + 10),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, STORE_ADDRESS)?;
            register_file.write_register(1, 12)?;
            register_file.write_register(2, 0x1122_3344)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let run_contract = super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::from_prepared_static_source_after_entry_source_guard(
        &mut machine,
        prepared_static_source,
        ArenaHandle::dummy(),
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(512),
    )
    .expect("expected prepared store-multiple loop run contract");
    let super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::BlockMemoryEntry(block_memory_run_contract) = &run_contract else {
        panic!("expected prepared BlockMemory entry run contract");
    };
    assert!(block_memory_run_contract.has_cached_payload_handle());
    assert!(!block_memory_run_contract.has_uncached_inline_payload());
    assert!(block_memory_run_contract.uses_thumb_store_multiple_loop_route());
    assert!(block_memory_run_contract.has_cached_thumb_store_multiple_loop_run_parts());

    let prepared_run_step = super::execute_prepared_static_foreground_execution_block_run_after_entry_source_guard(&mut machine, &run_contract)
        .unwrap()
        .expect("expected prepared Thumb store-multiple loop foreground route to execute")
        .into_active_block_tail_run_step();

    assert_eq!(prepared_run_step.executed_instruction_count(), 9);
    assert_eq!(read_word(&machine, STORE_ADDRESS), 0x1122_3344);
    assert_eq!(read_word(&machine, STORE_ADDRESS + 4), 0x1122_3344);
    assert_eq!(read_word(&machine, STORE_ADDRESS + 8), 0x1122_3344);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_block_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_block_memory_shared_image_foreground_entry_uses_local_payload_handle() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xC004u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x3904u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x4770u16.to_le_bytes());
    let block_memory_entry_imports = [
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            2,
            EffectGraphMemoryEffectLayout::block_memory_with_kind(EffectGraphMemoryEffectKind::BlockWrite, 0, 1u16 << 2, 2, 4, 1),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 4),
                0xD1FC,
                u64::from(ENTRY_ADDRESS + 10),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ];
    let mut source_machine = GbaMachine::new().unwrap();
    source_machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    let payload_imports = source_machine.build_static_arm7tdmi_prepared_payload_imports(&[], &block_memory_entry_imports, &[]);
    let payload_import_summary = payload_imports.summary();
    let imported_image = GbaMachine::build_static_arm7tdmi_imported_prepared_image_from_payload_batch_groups_with_identity(
        [GbaMachineArm7tdmiPreparedPayloadImportBatchGroup::new(
            vec![payload_imports],
            1,
        )],
        payload_import_summary,
        source_machine.static_arm7tdmi_prepared_image_identity(),
    );

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    assert!(machine.install_static_arm7tdmi_imported_prepared_image(imported_image));
    machine.set_execution_diagnostics_enabled(false);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, STORE_ADDRESS)?;
            register_file.write_register(1, 12)?;
            register_file.write_register(2, 0x1122_3344)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let run_contract = super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::from_prepared_static_source_after_entry_source_guard(
        &mut machine,
        prepared_static_source,
        ArenaHandle::dummy(),
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(512),
    )
    .expect("expected prepared store-multiple loop run contract");
    let super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::BlockMemoryEntry(block_memory_run_contract) = &run_contract else {
        panic!("expected prepared BlockMemory entry run contract");
    };
    assert!(block_memory_run_contract.has_cached_payload_handle());
    assert!(!block_memory_run_contract.has_uncached_inline_payload());
    assert!(block_memory_run_contract.uses_thumb_store_multiple_loop_route());

    let prepared_run_step = super::execute_prepared_static_foreground_execution_block_run_after_entry_source_guard(&mut machine, &run_contract)
        .unwrap()
        .expect("expected prepared shared-image Thumb store-multiple loop foreground route to execute")
        .into_active_block_tail_run_step();

    assert_eq!(prepared_run_step.executed_instruction_count(), 9);
    assert_eq!(read_word(&machine, STORE_ADDRESS), 0x1122_3344);
    assert_eq!(read_word(&machine, STORE_ADDRESS + 4), 0x1122_3344);
    assert_eq!(read_word(&machine, STORE_ADDRESS + 8), 0x1122_3344);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_block_memory_thumb_store_multiple_loop_stops_before_partial_tail_iteration() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xC004u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x3904u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x4770u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    let block_memory_entry_imports = [
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            2,
            EffectGraphMemoryEffectLayout::block_memory_with_kind(EffectGraphMemoryEffectKind::BlockWrite, 0, 1u16 << 2, 2, 4, 1),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 4),
                0xD1FC,
                u64::from(ENTRY_ADDRESS + 10),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ];
    let payload_imports = machine.build_static_arm7tdmi_prepared_payload_imports(&[], &block_memory_entry_imports, &[]);
    machine.import_static_arm7tdmi_prepared_payloads(&payload_imports);
    machine.set_execution_diagnostics_enabled(false);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, STORE_ADDRESS)?;
            register_file.write_register(1, 12)?;
            register_file.write_register(2, 0x1122_3344)
        })
        .unwrap();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 32)
        .unwrap()
        .expect("expected prepared hot store-multiple loop to execute one complete dynamic-exit iteration");

    assert_eq!(prepared_run_step.executed_instruction_count(), 3);
    assert_eq!(read_word(&machine, STORE_ADDRESS), 0x1122_3344);
    assert_eq!(read_word(&machine, STORE_ADDRESS + 4), 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), STORE_ADDRESS + 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 8);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 4
    );
}

#[test]
fn prepared_block_memory_entry_accepts_thumb_store_multiple_base_in_list() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xC103u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
                EffectGraphMemoryEffectKind::BlockWrite,
                1,
                0x0003,
                0x10,
                4,
                2,
                true,
                false,
                true,
            ),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x1122_3344)?;
            register_file.write_register(1, STORE_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared store-multiple with base in list to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(read_word(&machine, STORE_ADDRESS), 0x1122_3344);
    assert_eq!(read_word(&machine, STORE_ADDRESS + 4), STORE_ADDRESS);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), STORE_ADDRESS + 8);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_byte_count(), 8);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_block_memory_thumb_store_multiple_cycle_budget_reject_records_runtime_cycle_floor() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xC101u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind(EffectGraphMemoryEffectKind::BlockWrite, 1, 1, 0, 4, 1),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x1122_3344)?;
            register_file.write_register(1, STORE_ADDRESS)
        })
        .unwrap();
    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let initial_min_cycle_budget = super::prepared_static_min_cycle_budget(&machine, prepared_static_source);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, initial_min_cycle_budget - 1).unwrap();

    assert!(prepared_run_step.is_none());
    assert_eq!(read_word(&machine, STORE_ADDRESS), 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), STORE_ADDRESS);
    let updated_prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    assert!(super::prepared_static_min_cycle_budget(&machine, updated_prepared_static_source) > initial_min_cycle_budget);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 1);
    assert_eq!(
        counters.prepared_effect_block_entry_fallback_reason_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::CycleBudget.counter_index()]
            [GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory.index()],
        1
    );
}

#[test]
fn prepared_block_memory_entry_executes_thumb_store_multiple_safe_io_timer_word_with_runtime_flush() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const TM0CNT_LO_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_TM0CNT_LO_OFFSET as u32;
    const TM0CNT_HI_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_TM0CNT_HI_OFFSET as u32;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xC101u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind(EffectGraphMemoryEffectKind::BlockWrite, 1, 1, 0, 4, 1),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0080_1234)?;
            register_file.write_register(1, TM0CNT_LO_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared hot store-multiple safe-IO timer word store to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert!(prepared_run_step.requires_runtime_flush_after_read());
    assert!(!prepared_run_step.requires_post_instruction_dma_service());
    assert_eq!(read_halfword(&machine, TM0CNT_LO_ADDRESS), 0x1234);
    assert_eq!(read_halfword(&machine, TM0CNT_HI_ADDRESS), 0x0080);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), TM0CNT_LO_ADDRESS + 4);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_byte_count(), 4);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_block_memory_entry_accepts_hot_thumb_push_shape() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STACK_END_ADDRESS: u32 = 0x0200_2008;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xB510u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
                EffectGraphMemoryEffectKind::BlockWrite,
                ARM_STACK_POINTER_REGISTER_INDEX as u8,
                (1u16 << 4) | (1u16 << ARM_LINK_REGISTER_INDEX),
                4 | (u64::from(ARM_LINK_REGISTER_INDEX as u8) << 4),
                4,
                2,
                false,
                true,
                true,
            ),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(4, 0x1122_3344)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, 0x5566_7788)?;
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, STACK_END_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared hot push shape to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(read_word(&machine, STACK_END_ADDRESS - 8), 0x1122_3344);
    assert_eq!(read_word(&machine, STACK_END_ADDRESS - 4), 0x5566_7788);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        STACK_END_ADDRESS - 8
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_byte_count(), 8);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_block_memory_entry_aligns_misaligned_thumb_push_transfer_address() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STACK_END_ADDRESS: u32 = 0x0200_200A;
    const ALIGNED_TRANSFER_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xB510u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
                EffectGraphMemoryEffectKind::BlockWrite,
                ARM_STACK_POINTER_REGISTER_INDEX as u8,
                (1u16 << 4) | (1u16 << ARM_LINK_REGISTER_INDEX),
                4 | (u64::from(ARM_LINK_REGISTER_INDEX as u8) << 4),
                4,
                2,
                false,
                true,
                true,
            ),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(4, 0x1122_3344)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, 0x5566_7788)?;
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, STACK_END_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared misaligned push to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(read_word(&machine, ALIGNED_TRANSFER_ADDRESS), 0x1122_3344);
    assert_eq!(read_word(&machine, ALIGNED_TRANSFER_ADDRESS + 4), 0x5566_7788);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        STACK_END_ADDRESS - 8
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_byte_count(), 8);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_block_memory_entry_accepts_hot_thumb_load_multiple_layout_shape() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xCB03u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
                EffectGraphMemoryEffectKind::BlockRead,
                3,
                (1u16 << 0) | (1u16 << 1),
                1 << 4,
                4,
                2,
                true,
                false,
                true,
            ),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    write_word(&mut machine, LOAD_ADDRESS, 0x1122_3344);
    write_word(&mut machine, LOAD_ADDRESS + 4, 0x5566_7788);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(3, LOAD_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared hot load-multiple layout to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x1122_3344);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x5566_7788);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), LOAD_ADDRESS + 8);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_byte_count(), 8);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_block_memory_foreground_entry_packs_thumb_load_multiple_fallthrough_successor() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xCB03u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xCB03u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let block_memory_layout = EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
        EffectGraphMemoryEffectKind::BlockRead,
        3,
        (1u16 << 0) | (1u16 << 1),
        1 << 4,
        4,
        2,
        true,
        false,
        true,
    );
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            block_memory_layout,
        ),
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS + 2,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            block_memory_layout,
        ),
    ]);
    write_word(&mut machine, LOAD_ADDRESS, 0x1122_3344);
    write_word(&mut machine, LOAD_ADDRESS + 4, 0x5566_7788);
    write_word(&mut machine, LOAD_ADDRESS + 8, 0x99AA_BBCC);
    write_word(&mut machine, LOAD_ADDRESS + 12, 0xDDEE_FF00);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(3, LOAD_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let run_contract = super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::from_prepared_static_source_after_entry_source_guard(
        &mut machine,
        prepared_static_source,
        ArenaHandle::dummy(),
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(128),
    )
    .expect("expected prepared block-memory entry run contract");
    let super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::BlockMemoryEntry(block_memory_run_contract) = &run_contract else {
        panic!("expected prepared BlockMemory entry run contract");
    };
    assert!(block_memory_run_contract.uses_thumb_load_multiple_direct_safe_chain_route());

    let prepared_run_step = super::execute_prepared_static_foreground_execution_block_run_after_entry_source_guard(&mut machine, &run_contract)
        .unwrap()
        .expect("expected prepared load-multiple foreground chain to execute")
        .into_active_block_tail_run_step();

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x99AA_BBCC);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0xDDEE_FF00);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), LOAD_ADDRESS + 16);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_byte_count(), 16);
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_block_count(), 2);
}

#[test]
fn prepared_block_memory_foreground_entry_packs_thumb_load_multiple_terminal_pop_program_counter() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    const STACK_ADDRESS: u32 = 0x0200_3000;
    const TARGET_ADDRESS: u32 = 0x0800_0020;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xCB03u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xBD04u16.to_le_bytes());
    rom_bytes[0x20..0x22].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let load_multiple_layout = EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
        EffectGraphMemoryEffectKind::BlockRead,
        3,
        (1u16 << 0) | (1u16 << 1),
        1 << 4,
        4,
        2,
        true,
        false,
        true,
    );
    let pop_program_counter_layout = EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
        EffectGraphMemoryEffectKind::BlockRead,
        ARM_STACK_POINTER_REGISTER_INDEX as u8,
        (1u16 << 2) | (1u16 << ARM_PROGRAM_COUNTER_REGISTER_INDEX),
        2 | (u64::from(ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8) << 4),
        4,
        2,
        true,
        false,
        true,
    );
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            load_multiple_layout,
        ),
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS + 2,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            pop_program_counter_layout,
        ),
    ]);
    write_word(&mut machine, LOAD_ADDRESS, 0x1122_3344);
    write_word(&mut machine, LOAD_ADDRESS + 4, 0x5566_7788);
    write_word(&mut machine, STACK_ADDRESS, 0x99AA_BBCC);
    write_word(&mut machine, STACK_ADDRESS + 4, TARGET_ADDRESS | 1);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(3, LOAD_ADDRESS)?;
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, STACK_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let run_contract = super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::from_prepared_static_source_after_entry_source_guard(
        &mut machine,
        prepared_static_source,
        ArenaHandle::dummy(),
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(160),
    )
    .expect("expected prepared block-memory entry run contract");
    let super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::BlockMemoryEntry(block_memory_run_contract) = &run_contract else {
        panic!("expected prepared BlockMemory entry run contract");
    };
    assert!(block_memory_run_contract.uses_thumb_load_multiple_direct_safe_chain_route());

    let prepared_run_step = super::execute_prepared_static_foreground_execution_block_run_after_entry_source_guard(&mut machine, &run_contract)
        .unwrap()
        .expect("expected prepared load-multiple plus pop-PC chain to execute")
        .into_active_block_tail_run_step();

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x1122_3344);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x5566_7788);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x99AA_BBCC);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), LOAD_ADDRESS + 8);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        STACK_ADDRESS + 8
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        TARGET_ADDRESS + 4
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_byte_count(), 16);
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_block_count(), 2);
}

#[test]
fn prepared_block_memory_thumb_load_multiple_self_loop_repeats_under_budget() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xCB03u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xD1FDu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
                EffectGraphMemoryEffectKind::BlockRead,
                3,
                (1u16 << 0) | (1u16 << 1),
                1 << 4,
                4,
                2,
                true,
                false,
                true,
            ),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 2),
                0xD1FD,
                u64::from(ENTRY_ADDRESS + 8),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    for word_index in 0..64 {
        write_word(&mut machine, LOAD_ADDRESS + word_index * 4, 0xA000_0000u32.wrapping_add(word_index));
    }
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_zero(false);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(3, LOAD_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 512)
        .unwrap()
        .expect("expected prepared Thumb load-multiple self-loop to execute repeatedly");

    assert!(prepared_run_step.executed_instruction_count() > 2);
    assert_eq!(prepared_run_step.executed_instruction_count() % 2, 0);
    let executed_iteration_count = prepared_run_step.executed_instruction_count() / 2;
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(0).unwrap(),
        0xA000_0000u32.wrapping_add((executed_iteration_count - 1) * 2)
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(1).unwrap(),
        0xA000_0000u32.wrapping_add((executed_iteration_count - 1) * 2 + 1)
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(3).unwrap(),
        LOAD_ADDRESS + executed_iteration_count * 8
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 4
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(
        counters.prepared_effect_block_entry_execution_instruction_count(),
        prepared_run_step.executed_instruction_count() as u64
    );
    assert_eq!(
        counters.prepared_effect_block_payload_block_transfer_byte_count(),
        u64::from(executed_iteration_count) * 8
    );
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_block_memory_thumb_load_multiple_cycle_budget_reject_records_runtime_cycle_floor() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xCB03u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
                EffectGraphMemoryEffectKind::BlockRead,
                3,
                (1u16 << 0) | (1u16 << 1),
                1 << 4,
                4,
                2,
                true,
                false,
                true,
            ),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    write_word(&mut machine, LOAD_ADDRESS, 0x1122_3344);
    write_word(&mut machine, LOAD_ADDRESS + 4, 0x5566_7788);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(3, LOAD_ADDRESS))
        .unwrap();
    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let initial_min_cycle_budget = super::prepared_static_min_cycle_budget(&machine, prepared_static_source);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_source(&mut machine, prepared_static_source, initial_min_cycle_budget - 1).unwrap();

    assert!(prepared_run_step.is_none());
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), LOAD_ADDRESS);
    let updated_prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    assert!(super::prepared_static_min_cycle_budget(&machine, updated_prepared_static_source) > initial_min_cycle_budget);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 1);
    assert_eq!(
        counters.prepared_effect_block_entry_fallback_reason_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::CycleBudget.counter_index()]
            [GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory.index()],
        1
    );
}

#[test]
fn prepared_block_memory_thumb_load_multiple_runtime_reject_counts_runtime_guard() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xCB03u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
                EffectGraphMemoryEffectKind::BlockRead,
                3,
                (1u16 << 0) | (1u16 << 1),
                1 << 4,
                4,
                2,
                true,
                false,
                true,
            ),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(3, 0))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64).unwrap();

    assert!(prepared_run_step.is_none());
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 1);
    assert_eq!(
        counters.prepared_effect_block_entry_fallback_reason_counts()[GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::RuntimeGuard.counter_index()],
        1
    );
    assert_eq!(
        counters.prepared_effect_block_entry_fallback_reason_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::RuntimeGuard.counter_index()]
            [GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory.index()],
        1
    );
    assert_eq!(
        counters.prepared_block_memory_runtime_guard_reason_counts()
            [GbaMachineArm7tdmiPreparedBlockMemoryRuntimeGuardReason::ThumbLoadMultipleLoadProofMissing.index()],
        1
    );
    assert_eq!(
        counters.prepared_block_memory_runtime_guard_reason_region_counts()
            [GbaMachineArm7tdmiPreparedBlockMemoryRuntimeGuardReason::ThumbLoadMultipleLoadProofMissing.index()][0],
        1
    );
}

#[test]
fn prepared_block_memory_entry_executes_thumb_load_multiple_base_in_list_without_writeback() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xC903u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
                EffectGraphMemoryEffectKind::BlockRead,
                1,
                (1u16 << 0) | (1u16 << 1),
                1 << 4,
                4,
                2,
                true,
                false,
                false,
            ),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    write_word(&mut machine, LOAD_ADDRESS, 0x1122_3344);
    write_word(&mut machine, LOAD_ADDRESS + 4, 0x5566_7788);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(1, LOAD_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared base-in-list load-multiple layout to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x1122_3344);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x5566_7788);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_byte_count(), 8);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_block_memory_entry_accepts_hot_thumb_pop_layout_shape() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xBC30u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
                EffectGraphMemoryEffectKind::BlockRead,
                ARM_STACK_POINTER_REGISTER_INDEX as u8,
                (1u16 << 4) | (1u16 << 5),
                4 | (5 << 4),
                4,
                2,
                true,
                false,
                true,
            ),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    write_word(&mut machine, LOAD_ADDRESS, 0x1122_3344);
    write_word(&mut machine, LOAD_ADDRESS + 4, 0x5566_7788);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, LOAD_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared hot pop layout to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 0x1122_3344);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 0x5566_7788);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        LOAD_ADDRESS + 8
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_byte_count(), 8);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_block_memory_thumb_store_multiple_runtime_reject_counts_runtime_guard() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xC101u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind(EffectGraphMemoryEffectKind::BlockWrite, 1, 1, 0, 4, 1),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x1122_3344)?;
            register_file.write_register(1, GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_KEYINPUT_OFFSET))
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64).unwrap();

    assert!(prepared_run_step.is_none());
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 1);
    assert_eq!(
        counters.prepared_effect_block_entry_fallback_reason_counts()[GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::RuntimeGuard.counter_index()],
        1
    );
    assert_eq!(
        counters.prepared_effect_block_entry_fallback_reason_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::RuntimeGuard.counter_index()]
            [GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory.index()],
        1
    );
    assert_eq!(
        counters.prepared_block_memory_runtime_guard_reason_counts()
            [GbaMachineArm7tdmiPreparedBlockMemoryRuntimeGuardReason::ThumbStoreMultipleStoreSurfaceUnavailable.index()],
        1
    );
    assert_eq!(
        counters.prepared_block_memory_runtime_guard_reason_region_counts()
            [GbaMachineArm7tdmiPreparedBlockMemoryRuntimeGuardReason::ThumbStoreMultipleStoreSurfaceUnavailable.index()][4],
        1
    );
}

#[test]
fn prepared_block_memory_entry_executes_thumb_pop_indirect_branch_exit() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    const TARGET_ADDRESS: u32 = 0x0800_0020;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xBC02u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x4708u16.to_le_bytes());
    rom_bytes[0x20..0x22].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
                EffectGraphMemoryEffectKind::BlockRead,
                ARM_STACK_POINTER_REGISTER_INDEX as u8,
                1u16 << 1,
                1,
                4,
                1,
                true,
                false,
                true,
            ),
            EffectGraphPreparedExitContract::indirect_branch(u64::from(ENTRY_ADDRESS + 2), 0x4708),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    write_word(&mut machine, LOAD_ADDRESS, TARGET_ADDRESS | 1);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, LOAD_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 128)
        .unwrap()
        .expect("expected prepared pop plus indirect branch exit to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), TARGET_ADDRESS | 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        LOAD_ADDRESS + 4
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        TARGET_ADDRESS + 4
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_byte_count(), 4);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_block_memory_entry_accepts_hot_thumb_pop_program_counter_layout_shape() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    const TARGET_ADDRESS: u32 = 0x0800_0020;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xBD01u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    rom_bytes[0x20..0x22].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
                EffectGraphMemoryEffectKind::BlockRead,
                ARM_STACK_POINTER_REGISTER_INDEX as u8,
                (1u16 << 0) | (1u16 << ARM_PROGRAM_COUNTER_REGISTER_INDEX),
                u64::from(ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8) << 4,
                4,
                2,
                true,
                false,
                true,
            ),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    write_word(&mut machine, LOAD_ADDRESS, 0x1122_3344);
    write_word(&mut machine, LOAD_ADDRESS + 4, TARGET_ADDRESS | 1);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, LOAD_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 128)
        .unwrap()
        .expect("expected prepared hot pop-PC layout to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x1122_3344);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        LOAD_ADDRESS + 8
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        TARGET_ADDRESS + 4
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_byte_count(), 8);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_block_memory_entry_aligns_misaligned_thumb_pop_program_counter_transfer_address() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STACK_ADDRESS: u32 = 0x0200_2002;
    const ALIGNED_TRANSFER_ADDRESS: u32 = 0x0200_2000;
    const TARGET_ADDRESS: u32 = 0x0800_0020;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xBD01u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    rom_bytes[0x20..0x22].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
                EffectGraphMemoryEffectKind::BlockRead,
                ARM_STACK_POINTER_REGISTER_INDEX as u8,
                (1u16 << 0) | (1u16 << ARM_PROGRAM_COUNTER_REGISTER_INDEX),
                u64::from(ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8) << 4,
                4,
                2,
                true,
                false,
                true,
            ),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    write_word(&mut machine, ALIGNED_TRANSFER_ADDRESS, 0x1122_3344);
    write_word(&mut machine, ALIGNED_TRANSFER_ADDRESS + 4, TARGET_ADDRESS | 1);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, STACK_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 128)
        .unwrap()
        .expect("expected prepared misaligned pop-PC to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x1122_3344);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        STACK_ADDRESS + 8
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        TARGET_ADDRESS + 4
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_byte_count(), 8);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_block_memory_entry_accepts_hot_arm_store_multiple_layout_shape() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..4].copy_from_slice(&0xE8A1_0005u32.to_le_bytes());
    rom_bytes[4..8].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Arm,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
                EffectGraphMemoryEffectKind::BlockWrite,
                1,
                (1u16 << 0) | (1u16 << 2),
                2 << 4,
                4,
                2,
                true,
                false,
                true,
            ),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    initialize_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x1122_3344)?;
            register_file.write_register(1, STORE_ADDRESS)?;
            register_file.write_register(2, 0x5566_7788)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared ARM store-multiple layout to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(read_word(&machine, STORE_ADDRESS), 0x1122_3344);
    assert_eq!(read_word(&machine, STORE_ADDRESS + 4), 0x5566_7788);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), STORE_ADDRESS + 8);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_byte_count(), 8);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_block_memory_entry_accepts_hot_arm_load_multiple_layout_shape() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..4].copy_from_slice(&0xE8B3_0003u32.to_le_bytes());
    rom_bytes[4..8].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Arm,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
                EffectGraphMemoryEffectKind::BlockRead,
                3,
                (1u16 << 0) | (1u16 << 1),
                1 << 4,
                4,
                2,
                true,
                false,
                true,
            ),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    write_word(&mut machine, LOAD_ADDRESS, 0x1122_3344);
    write_word(&mut machine, LOAD_ADDRESS + 4, 0x5566_7788);
    initialize_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(3, LOAD_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared ARM load-multiple layout to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x1122_3344);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x5566_7788);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), LOAD_ADDRESS + 8);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_byte_count(), 8);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_block_memory_entry_accepts_arm_load_multiple_base_in_list_without_writeback() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..4].copy_from_slice(&0xE890_000Fu32.to_le_bytes());
    rom_bytes[4..8].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Arm,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
                EffectGraphMemoryEffectKind::BlockRead,
                0,
                (1u16 << 0) | (1u16 << 1) | (1u16 << 2) | (1u16 << 3),
                0x3210,
                4,
                4,
                true,
                false,
                false,
            ),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    write_word(&mut machine, LOAD_ADDRESS, 0x1122_3344);
    write_word(&mut machine, LOAD_ADDRESS + 4, 0x5566_7788);
    write_word(&mut machine, LOAD_ADDRESS + 8, 0x99AA_BBCC);
    write_word(&mut machine, LOAD_ADDRESS + 12, 0xDDEE_FF00);
    initialize_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(0, LOAD_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared ARM base-in-list load-multiple layout to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x1122_3344);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x5566_7788);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x99AA_BBCC);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0xDDEE_FF00);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_byte_count(), 16);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_block_memory_entry_accepts_hot_thumb_load_multiple_shape() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xCB01u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind(EffectGraphMemoryEffectKind::BlockRead, 3, 1, 0, 4, 1),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    write_word(&mut machine, LOAD_ADDRESS, 0x1122_3344);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(3, LOAD_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared hot load-multiple shape to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x1122_3344);
    assert_eq!(
        machine
            .arm7tdmi_performance_counters()
            .prepared_effect_block_entry_fallback_count(),
        0
    );
}

#[test]
fn prepared_block_memory_entry_executes_thumb_single_register_block_copy_pairs() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    const STORE_ADDRESS: u32 = 0x0200_3000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    for pair_index in 0..4 {
        let byte_offset = pair_index * 4;
        rom_bytes[byte_offset..byte_offset + 2].copy_from_slice(&0xCB01u16.to_le_bytes());
        rom_bytes[byte_offset + 2..byte_offset + 4].copy_from_slice(&0xC101u16.to_le_bytes());
    }
    rom_bytes[16..18].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            8,
            EffectGraphMemoryEffectLayout::copy(3, 1, 0, 4, 4, 0, 0),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    for word_index in 0..4 {
        write_word(&mut machine, LOAD_ADDRESS + word_index * 4, 0x1122_3344u32.wrapping_add(word_index));
    }
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, STORE_ADDRESS)?;
            register_file.write_register(3, LOAD_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 256)
        .unwrap()
        .expect("expected prepared Thumb single-register block copy pairs to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 8);
    for word_index in 0..4 {
        assert_eq!(read_word(&machine, STORE_ADDRESS + word_index * 4), 0x1122_3344u32.wrapping_add(word_index));
    }
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x1122_3347);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), STORE_ADDRESS + 16);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), LOAD_ADDRESS + 16);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 20
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 8);
    assert_eq!(counters.prepared_effect_block_payload_copy_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_copy_transfer_byte_count(), 16);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_block_memory_foreground_entry_packs_single_thumb_copy_pair() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    const STORE_ADDRESS: u32 = 0x0200_3000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xCB01u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xC101u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            2,
            EffectGraphMemoryEffectLayout::copy(3, 1, 0, 4, 1, 0, 0),
        ),
    ]);
    write_word(&mut machine, LOAD_ADDRESS, 0x1122_3344);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, STORE_ADDRESS)?;
            register_file.write_register(3, LOAD_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let run_contract = super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::from_prepared_static_source_after_entry_source_guard(
        &mut machine,
        prepared_static_source,
        ArenaHandle::dummy(),
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(64),
    )
    .expect("expected prepared block-memory entry run contract");
    let super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::BlockMemoryEntry(block_memory_run_contract) = &run_contract else {
        panic!("expected prepared BlockMemory entry run contract");
    };
    assert!(block_memory_run_contract.uses_thumb_single_register_copy_direct_safe_chain_route());

    let prepared_run_step = super::execute_prepared_static_foreground_execution_block_run_after_entry_source_guard(&mut machine, &run_contract)
        .unwrap()
        .expect("expected prepared singleton copy-pair foreground route to execute")
        .into_active_block_tail_run_step();

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert_eq!(read_word(&machine, STORE_ADDRESS), 0x1122_3344);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x1122_3344);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), STORE_ADDRESS + 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), LOAD_ADDRESS + 4);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(counters.prepared_effect_block_payload_copy_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_copy_transfer_byte_count(), 4);
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_block_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_block_memory_foreground_entry_packs_thumb_single_register_copy_fallthrough_successor() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    const STORE_ADDRESS: u32 = 0x0200_3000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xCB01u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xC101u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xCB01u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0xC101u16.to_le_bytes());
    rom_bytes[8..10].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let copy_layout = EffectGraphMemoryEffectLayout::copy(3, 1, 0, 4, 1, 0, 0);
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            2,
            copy_layout,
        ),
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS + 4,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            2,
            copy_layout,
        ),
    ]);
    write_word(&mut machine, LOAD_ADDRESS, 0x1122_3344);
    write_word(&mut machine, LOAD_ADDRESS + 4, 0x5566_7788);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, STORE_ADDRESS)?;
            register_file.write_register(3, LOAD_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let run_contract = super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::from_prepared_static_source_after_entry_source_guard(
        &mut machine,
        prepared_static_source,
        ArenaHandle::dummy(),
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(128),
    )
    .expect("expected prepared block-memory entry run contract");
    let super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::BlockMemoryEntry(block_memory_run_contract) = &run_contract else {
        panic!("expected prepared BlockMemory entry run contract");
    };
    assert!(block_memory_run_contract.uses_thumb_single_register_copy_direct_safe_chain_route());

    let prepared_run_step = super::execute_prepared_static_foreground_execution_block_run_after_entry_source_guard(&mut machine, &run_contract)
        .unwrap()
        .expect("expected prepared copy-pair foreground chain to execute")
        .into_active_block_tail_run_step();

    assert_eq!(prepared_run_step.executed_instruction_count(), 4);
    assert_eq!(read_word(&machine, STORE_ADDRESS), 0x1122_3344);
    assert_eq!(read_word(&machine, STORE_ADDRESS + 4), 0x5566_7788);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x5566_7788);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), STORE_ADDRESS + 8);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), LOAD_ADDRESS + 8);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 4);
    assert_eq!(counters.prepared_effect_block_payload_copy_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_copy_transfer_byte_count(), 8);
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_block_count(), 2);
}

#[test]
fn prepared_block_memory_entry_executes_thumb_single_register_copy_pair_to_safe_io_timer_word() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    const TM0CNT_LO_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_TM0CNT_LO_OFFSET as u32;
    const TM0CNT_HI_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_TM0CNT_HI_OFFSET as u32;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xCB01u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xC101u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            2,
            EffectGraphMemoryEffectLayout::copy(3, 1, 0, 4, 1, 0, 0),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    write_word(&mut machine, LOAD_ADDRESS, 0x0080_1234);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, TM0CNT_LO_ADDRESS)?;
            register_file.write_register(3, LOAD_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 128)
        .unwrap()
        .expect("expected prepared Thumb copy pair to execute safe-IO timer word store");

    assert_eq!(prepared_run_step.executed_instruction_count(), 2);
    assert!(prepared_run_step.requires_runtime_flush_after_read());
    assert!(!prepared_run_step.requires_post_instruction_dma_service());
    assert_eq!(read_halfword(&machine, TM0CNT_LO_ADDRESS), 0x1234);
    assert_eq!(read_halfword(&machine, TM0CNT_HI_ADDRESS), 0x0080);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0080_1234);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), TM0CNT_LO_ADDRESS + 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), LOAD_ADDRESS + 4);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(counters.prepared_effect_block_payload_copy_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_copy_transfer_byte_count(), 4);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_thumb_copy_runtime_guard_reject_does_not_suppress_entry() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    const STORE_ADDRESS: u32 = 0x0200_3000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    for pair_index in 0..4 {
        let byte_offset = pair_index * 4;
        rom_bytes[byte_offset..byte_offset + 2].copy_from_slice(&0xCB01u16.to_le_bytes());
        rom_bytes[byte_offset + 2..byte_offset + 4].copy_from_slice(&0xC101u16.to_le_bytes());
    }
    rom_bytes[16..18].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            8,
            EffectGraphMemoryEffectLayout::copy(3, 1, 0, 4, 4, 0, 0),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    for word_index in 0..4 {
        write_word(&mut machine, LOAD_ADDRESS + word_index * 4, 0x5566_7788u32.wrapping_add(word_index));
    }
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, STORE_ADDRESS)?;
            register_file.write_register(3, LOAD_ADDRESS + 2)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let guarded_run = execute_prepared_static_span_run_for_current_execution(&mut machine, 256).unwrap();

    assert!(guarded_run.is_none());
    assert_eq!(
        machine
            .arm7tdmi_performance_counters()
            .prepared_effect_block_entry_fallback_count(),
        1
    );
    assert_eq!(
        machine
            .arm7tdmi_performance_counters()
            .prepared_block_memory_runtime_guard_reason_counts()[GbaMachineArm7tdmiPreparedBlockMemoryRuntimeGuardReason::CopyPairUnalignedAddress.index()],
        1
    );
    assert_eq!(
        machine
            .arm7tdmi_performance_counters()
            .prepared_block_memory_runtime_guard_reason_region_counts()
            [GbaMachineArm7tdmiPreparedBlockMemoryRuntimeGuardReason::CopyPairUnalignedAddress.index()][2],
        1
    );
    assert!(
        super::prepared_static_instruction_execution_source_for_current_execution_without_recording_lookup(&mut machine)
            .unwrap()
            .is_some()
    );

    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(3, LOAD_ADDRESS))
        .unwrap();
    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 256)
        .unwrap()
        .expect("expected prepared copy to execute after runtime guard clears");

    assert_eq!(prepared_run_step.executed_instruction_count(), 8);
    assert_eq!(read_word(&machine, STORE_ADDRESS), 0x5566_7788);
    assert_eq!(
        machine
            .arm7tdmi_performance_counters()
            .prepared_effect_block_payload_copy_count(),
        1
    );
}

#[test]
fn prepared_thumb_copy_decline_uses_threshold_before_suppression() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    const STORE_ADDRESS: u32 = 0x0200_3000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    for pair_index in 0..4 {
        let byte_offset = pair_index * 4;
        rom_bytes[byte_offset..byte_offset + 2].copy_from_slice(&0xCB01u16.to_le_bytes());
        rom_bytes[byte_offset + 2..byte_offset + 4].copy_from_slice(&0xC101u16.to_le_bytes());
    }
    rom_bytes[4..6].copy_from_slice(&0x1C00u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            8,
            EffectGraphMemoryEffectLayout::copy(3, 1, 0, 4, 4, 0, 0),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, STORE_ADDRESS)?;
            register_file.write_register(3, LOAD_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let declined_run = execute_prepared_static_span_run_for_current_execution(&mut machine, 256).unwrap();

    assert!(declined_run.is_none());
    assert_eq!(
        machine
            .arm7tdmi_performance_counters()
            .prepared_effect_block_entry_fallback_count(),
        1
    );
    assert!(
        super::prepared_static_instruction_execution_source_for_current_execution_without_recording_lookup(&mut machine)
            .unwrap()
            .is_some()
    );
}

#[test]
fn prepared_block_memory_entry_executes_thumb_single_register_block_copy_loop_until_exit() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    const STORE_ADDRESS: u32 = 0x0200_3000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    for pair_index in 0..4 {
        let byte_offset = pair_index * 4;
        rom_bytes[byte_offset..byte_offset + 2].copy_from_slice(&0xCB01u16.to_le_bytes());
        rom_bytes[byte_offset + 2..byte_offset + 4].copy_from_slice(&0xC101u16.to_le_bytes());
    }
    rom_bytes[16..18].copy_from_slice(&0x3A10u16.to_le_bytes());
    rom_bytes[18..20].copy_from_slice(&0x2A0Fu16.to_le_bytes());
    rom_bytes[20..22].copy_from_slice(&0xD8F4u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            10,
            EffectGraphMemoryEffectLayout::copy(3, 1, 0, 4, 4, 0, 0),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 20),
                0xD8F4,
                u64::from(ENTRY_ADDRESS + 24),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    for word_index in 0..8 {
        write_word(&mut machine, LOAD_ADDRESS + word_index * 4, 0xAABB_CCDDu32.wrapping_add(word_index));
    }
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, STORE_ADDRESS)?;
            register_file.write_register(2, 32)?;
            register_file.write_register(3, LOAD_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 512)
        .unwrap()
        .expect("expected prepared Thumb copy-loop to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 21);
    for word_index in 0..8 {
        assert_eq!(read_word(&machine, STORE_ADDRESS + word_index * 4), 0xAABB_CCDDu32.wrapping_add(word_index));
    }
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0xAABB_CCE4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), STORE_ADDRESS + 32);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), LOAD_ADDRESS + 32);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 24
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 21);
    assert_eq!(counters.prepared_effect_block_payload_copy_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_copy_transfer_byte_count(), 32);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_block_memory_foreground_entry_routes_thumb_single_register_copy_loop_directly() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    const STORE_ADDRESS: u32 = 0x0200_3000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    for pair_index in 0..4 {
        let byte_offset = pair_index * 4;
        rom_bytes[byte_offset..byte_offset + 2].copy_from_slice(&0xCB01u16.to_le_bytes());
        rom_bytes[byte_offset + 2..byte_offset + 4].copy_from_slice(&0xC101u16.to_le_bytes());
    }
    rom_bytes[16..18].copy_from_slice(&0x3A10u16.to_le_bytes());
    rom_bytes[18..20].copy_from_slice(&0x2A0Fu16.to_le_bytes());
    rom_bytes[20..22].copy_from_slice(&0xD8F4u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            10,
            EffectGraphMemoryEffectLayout::copy(3, 1, 0, 4, 4, 0, 0),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 20),
                0xD8F4,
                u64::from(ENTRY_ADDRESS + 24),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);
    machine.set_execution_diagnostics_enabled(false);
    for word_index in 0..8 {
        write_word(&mut machine, LOAD_ADDRESS + word_index * 4, 0xAABB_CCDDu32.wrapping_add(word_index));
    }
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, STORE_ADDRESS)?;
            register_file.write_register(2, 32)?;
            register_file.write_register(3, LOAD_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut machine);
    let run_contract = super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::from_prepared_static_source_after_entry_source_guard(
        &mut machine,
        prepared_static_source,
        ArenaHandle::dummy(),
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(512),
    )
    .expect("expected prepared block-memory copy-loop run contract");
    let super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::BlockMemoryEntry(block_memory_run_contract) = &run_contract else {
        panic!("expected prepared BlockMemory entry run contract");
    };
    assert!(block_memory_run_contract.uses_thumb_single_register_copy_loop_route());

    let prepared_run_step = super::execute_prepared_static_foreground_execution_block_run_after_entry_source_guard(&mut machine, &run_contract)
        .unwrap()
        .expect("expected prepared Thumb copy-loop foreground route to execute")
        .into_active_block_tail_run_step();

    assert_eq!(prepared_run_step.executed_instruction_count(), 21);
    for word_index in 0..8 {
        assert_eq!(read_word(&machine, STORE_ADDRESS + word_index * 4), 0xAABB_CCDDu32.wrapping_add(word_index));
    }
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_block_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_thumb_copy_loop_body_commits_when_terminal_branch_exceeds_budget() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    const STORE_ADDRESS: u32 = 0x0200_3000;

    fn build_machine() -> GbaMachine {
        let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
        for pair_index in 0..4 {
            let byte_offset = pair_index * 4;
            rom_bytes[byte_offset..byte_offset + 2].copy_from_slice(&0xCB01u16.to_le_bytes());
            rom_bytes[byte_offset + 2..byte_offset + 4].copy_from_slice(&0xC101u16.to_le_bytes());
        }
        rom_bytes[16..18].copy_from_slice(&0x3A10u16.to_le_bytes());
        rom_bytes[18..20].copy_from_slice(&0x2A0Fu16.to_le_bytes());
        rom_bytes[20..22].copy_from_slice(&0xD8F4u16.to_le_bytes());
        let mut machine = GbaMachine::new().unwrap();
        machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
                ENTRY_ADDRESS,
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
                10,
                EffectGraphMemoryEffectLayout::copy(3, 1, 0, 4, 4, 0, 0),
                EffectGraphPreparedExitContract::conditional_branch(
                    u64::from(ENTRY_ADDRESS + 20),
                    0xD8F4,
                    u64::from(ENTRY_ADDRESS + 24),
                    u64::from(ENTRY_ADDRESS + 4),
                ),
            ),
        ]);
        machine.set_execution_diagnostics_enabled(false);
        for word_index in 0..8 {
            write_word(&mut machine, LOAD_ADDRESS + word_index * 4, 0x1122_3344u32.wrapping_add(word_index));
        }
        initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
        machine
            .with_arm7tdmi_register_file_mut(|register_file| {
                register_file.write_register(1, STORE_ADDRESS)?;
                register_file.write_register(2, 32)?;
                register_file.write_register(3, LOAD_ADDRESS)
            })
            .unwrap();
        machine.set_arm7tdmi_performance_counters_enabled(true);
        machine.reset_arm7tdmi_performance_counters();
        machine
    }

    let mut full_budget_run = None;
    for cycle_budget in 1..512 {
        let mut full_budget_machine = build_machine();
        let prepared_static_source = prepared_static_block_entry_source_for_current_execution_without_recording_lookup(&mut full_budget_machine);
        let run_contract = super::GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::from_prepared_static_source_after_entry_source_guard(
            &mut full_budget_machine,
            prepared_static_source,
            ArenaHandle::dummy(),
            GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(cycle_budget),
        )
        .expect("expected prepared Thumb copy-loop foreground run contract");
        let Some(run_step) =
            super::execute_prepared_static_foreground_execution_block_run_after_entry_source_guard(&mut full_budget_machine, &run_contract).unwrap()
        else {
            continue;
        };
        if run_step
            .active_block_tail_run_step()
            .executed_instruction_count()
            == 11
        {
            full_budget_run = Some((full_budget_machine, run_step));
            break;
        }
    }
    let (full_budget_machine, full_budget_run_step) =
        full_budget_run.expect("expected a budget that executes the first prepared Thumb copy-loop terminal branch");
    let full_budget_active_run_step = full_budget_run_step.active_block_tail_run_step();
    assert_eq!(full_budget_active_run_step.executed_instruction_count(), 11);
    assert_eq!(
        full_budget_machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 4
    );
    let same_entry_successor_source = full_budget_run_step
        .trusted_static_exit()
        .and_then(|trusted_static_exit| trusted_static_exit.successor_source())
        .expect("expected same-entry Thumb copy-loop run to carry its prepared successor");
    assert_eq!(same_entry_successor_source.instruction_address(), ENTRY_ADDRESS);
    assert_eq!(same_entry_successor_source.execution_mode(), ArmExecutionMode::Thumb);

    let mut tight_budget_machine = build_machine();
    let tight_budget_run_step =
        execute_prepared_static_span_run_for_current_execution(&mut tight_budget_machine, full_budget_active_run_step.cycle_count().saturating_sub(1))
            .unwrap()
            .expect("expected tight-budget prepared Thumb copy-loop body to commit before the terminal branch");

    assert_eq!(tight_budget_run_step.executed_instruction_count(), 10);
    for word_index in 0..4 {
        assert_eq!(
            read_word(&tight_budget_machine, STORE_ADDRESS + word_index * 4),
            0x1122_3344u32.wrapping_add(word_index)
        );
    }
    assert_eq!(
        tight_budget_machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 24
    );
    assert_eq!(
        tight_budget_machine
            .arm7tdmi_performance_counters()
            .prepared_effect_block_payload_copy_transfer_byte_count(),
        16
    );
    assert_eq!(
        tight_budget_machine
            .arm7tdmi_performance_counters()
            .prepared_effect_block_entry_fallback_count(),
        0
    );

    let mut exact_body_budget_machine = build_machine();
    let exact_body_budget_run_step =
        execute_prepared_static_span_run_for_current_execution(&mut exact_body_budget_machine, tight_budget_run_step.cycle_count())
            .unwrap()
            .expect("expected exact-body-budget prepared Thumb copy-loop body to commit without the terminal branch");
    assert_eq!(exact_body_budget_run_step.executed_instruction_count(), 10);
    assert_eq!(exact_body_budget_run_step.cycle_count(), tight_budget_run_step.cycle_count());
    assert_eq!(
        exact_body_budget_machine
            .arm7tdmi_performance_counters()
            .prepared_effect_block_entry_fallback_count(),
        0
    );
    assert_eq!(
        exact_body_budget_machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 24
    );

    let mut partial_pair_run = None;
    for cycle_budget in 1..full_budget_active_run_step.cycle_count() {
        let mut partial_budget_machine = build_machine();
        let Some(partial_run_step) = execute_prepared_static_span_run_for_current_execution(&mut partial_budget_machine, cycle_budget).unwrap() else {
            continue;
        };
        if partial_run_step.executed_instruction_count() < 10 {
            partial_pair_run = Some((partial_budget_machine, partial_run_step));
            break;
        }
    }
    let (partial_budget_machine, partial_run_step) = partial_pair_run.expect("expected at least one budget to commit a partial copy-pair prefix");
    assert_ne!(partial_run_step.executed_instruction_count(), 0);
    assert_eq!(partial_run_step.executed_instruction_count() % 2, 0);
    let copied_pair_count = partial_run_step.executed_instruction_count() / 2;
    for word_index in 0..copied_pair_count {
        assert_eq!(
            read_word(&partial_budget_machine, STORE_ADDRESS + word_index * 4),
            0x1122_3344u32.wrapping_add(word_index)
        );
    }
    assert_eq!(
        partial_budget_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        STORE_ADDRESS + copied_pair_count * 4
    );
    assert_eq!(
        partial_budget_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        LOAD_ADDRESS + copied_pair_count * 4
    );
    assert_eq!(
        partial_budget_machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + partial_run_step.executed_instruction_count() * 2 + 4
    );
    assert_eq!(
        partial_budget_machine
            .arm7tdmi_performance_counters()
            .prepared_effect_block_payload_copy_transfer_byte_count(),
        u64::from(copied_pair_count * 4)
    );
}

#[test]
fn step_enters_prepared_effect_block_from_current_pc() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[8..10].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .stage_and_import_arm7tdmi_rom_block_cache_for_execution_candidate(GbaMachineArm7tdmiRomBlockWarmupCandidate::new(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            4,
        ))
        .unwrap();
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        4,
    )]);
    machine.clear_active_arm7tdmi_block_cursor();
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    machine.step(64).unwrap();

    assert_ne!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 4
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert!(counters.prepared_effect_block_entry_lookup_count() >= 1);
    assert_eq!(counters.prepared_effect_block_entry_hit_count(), 0);
    assert!(counters.prepared_effect_block_entry_execution_count() >= 1);
    assert!(counters.prepared_effect_block_entry_execution_instruction_count() >= 4);
    assert!(counters.prepared_effect_block_entry_execution_max_instruction_count() >= 4);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn step_executes_adjacent_multi_op_prepared_entries_as_one_span() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[8..10].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 2),
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new(ENTRY_ADDRESS + 4, ArmExecutionMode::Thumb, 2),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    machine.step(64).unwrap();

    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 2);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 4);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_instruction_count(), 4);
    assert_eq!(counters.prepared_static_execution_block_span_block_count(), 2);
    assert_eq!(counters.prepared_static_runtime_batch_flush_count(), 1);
    assert_eq!(
        counters.prepared_static_runtime_batch_cycle_count(),
        counters.prepared_static_runtime_batch_max_cycle_count()
    );
    assert!(counters.prepared_static_runtime_batch_cycle_count() != 0);
    assert_eq!(machine.arm7tdmi_prepared_static_runtime_quiet_window_reuse_count(), 0);
}

#[test]
fn prepared_static_span_run_stops_after_prefix_member_without_trusting_next_entry() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;

    fn build_machine() -> GbaMachine {
        let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
        rom_bytes[0..2].copy_from_slice(&0x21ABu16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x3102u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0x2204u16.to_le_bytes());
        rom_bytes[6..8].copy_from_slice(&0xE7FEu16.to_le_bytes());
        let mut machine = GbaMachine::new().unwrap();
        machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        machine.set_execution_diagnostics_enabled(false);
        machine.import_static_arm7tdmi_prepared_register_entries(&[
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 2),
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(ENTRY_ADDRESS + 4, ArmExecutionMode::Thumb, 1),
        ]);
        initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
        machine.set_arm7tdmi_performance_counters_enabled(true);
        machine.reset_arm7tdmi_performance_counters();
        machine
    }

    let mut full_budget_machine = build_machine();
    let full_prepared_static_source = prepared_static_block_entry_source_for_current_execution(&mut full_budget_machine);
    let full_span_run_contract = super::prepared_static_execution_block_span_run_contract_for_source(
        &full_budget_machine,
        full_prepared_static_source,
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(64),
    )
    .expect("expected full-budget prepared static span run contract");
    let full_run_step = super::execute_prepared_static_execution_block_span_run(&mut full_budget_machine, full_span_run_contract)
        .unwrap()
        .expect("expected full-budget prepared static span to execute");
    assert_eq!(full_run_step.executed_instruction_count(), 3);

    let mut prefix_run = None;
    for cycle_budget in 1..full_run_step.cycle_count() {
        let mut prefix_budget_machine = build_machine();
        let prepared_static_source = prepared_static_block_entry_source_for_current_execution(&mut prefix_budget_machine);
        let span_run_contract = super::prepared_static_execution_block_span_run_contract_for_source(
            &prefix_budget_machine,
            prepared_static_source,
            GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(cycle_budget),
        )
        .expect("expected prefix-budget prepared static span run contract");
        let Some(prefix_run_step) = super::execute_prepared_static_execution_block_span_run(&mut prefix_budget_machine, span_run_contract).unwrap() else {
            continue;
        };
        if prefix_run_step.executed_instruction_count() == 1 {
            prefix_run = Some((prefix_budget_machine, prefix_run_step));
            break;
        }
    }

    let (prefix_budget_machine, prefix_run_step) = prefix_run.expect("expected a budget that commits only the first span member prefix");
    assert_eq!(prefix_run_step.executed_instruction_count(), 1);
    assert_eq!(
        prefix_budget_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xAB
    );
    assert_eq!(
        prefix_budget_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        0
    );
    assert_eq!(
        prefix_budget_machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 6
    );
    let counters = prefix_budget_machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_instruction_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_block_count(), 1);
}

#[test]
fn prepared_static_span_run_stops_before_member_with_too_little_remaining_budget() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_ADDRESS: u32 = 0x0200_2000;

    fn build_machine() -> GbaMachine {
        let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
        rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0xC101u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
        let mut machine = GbaMachine::new().unwrap();
        machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        machine.set_execution_diagnostics_enabled(false);
        machine.import_static_arm7tdmi_prepared_entries(
            &[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
                ENTRY_ADDRESS,
                ArmExecutionMode::Thumb,
                1,
            )],
            &[
                GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
                    ENTRY_ADDRESS + 2,
                    ArmExecutionMode::Thumb,
                    GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
                    1,
                    EffectGraphMemoryEffectLayout::block_memory_with_kind(EffectGraphMemoryEffectKind::BlockWrite, 1, 1, 0, 4, 1),
                ),
            ],
        );
        initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
        machine
            .with_arm7tdmi_register_file_mut(|register_file| {
                register_file.write_register(0, 0x1122_3344)?;
                register_file.write_register(1, STORE_ADDRESS)
            })
            .unwrap();
        machine.set_arm7tdmi_performance_counters_enabled(true);
        machine.reset_arm7tdmi_performance_counters();
        machine
    }

    let mut full_budget_machine = build_machine();
    let full_budget_run_step = execute_prepared_static_span_run_for_current_execution(&mut full_budget_machine, 64)
        .unwrap()
        .expect("expected full-budget prepared mixed span to execute");
    assert_eq!(full_budget_run_step.executed_instruction_count(), 2);

    let mut prefix_run = None;
    for cycle_budget in 1..full_budget_run_step.cycle_count() {
        let mut prefix_budget_machine = build_machine();
        let Some(prefix_run_step) = execute_prepared_static_span_run_for_current_execution(&mut prefix_budget_machine, cycle_budget).unwrap() else {
            continue;
        };
        if prefix_run_step.executed_instruction_count() == 1 {
            prefix_run = Some((prefix_budget_machine, prefix_run_step));
            break;
        }
    }

    let (prefix_budget_machine, prefix_run_step) = prefix_run.expect("expected a budget that commits the register prefix before the block-memory member");
    assert_eq!(prefix_run_step.executed_instruction_count(), 1);
    assert_eq!(read_word(&prefix_budget_machine, STORE_ADDRESS), 0);
    assert_eq!(
        prefix_budget_machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 6
    );
    let counters = prefix_budget_machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_instruction_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_block_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
    assert_eq!(
        counters.prepared_effect_block_entry_fallback_reason_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::CycleBudget.counter_index()]
            [GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory.index()],
        0
    );
}

#[test]
fn prepared_static_span_run_executes_adjacent_single_op_entries_without_pc_relookup() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[8..10].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 1),
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new(ENTRY_ADDRESS + 2, ArmExecutionMode::Thumb, 1),
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new(ENTRY_ADDRESS + 4, ArmExecutionMode::Thumb, 1),
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new(ENTRY_ADDRESS + 6, ArmExecutionMode::Thumb, 1),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution(&mut machine);
    let span_run_contract = super::prepared_static_execution_block_span_run_contract_for_source(
        &machine,
        prepared_static_source,
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(128),
    )
    .expect("expected prepared static span run contract");
    assert_eq!(span_run_contract.span().count(), 4);
    let prepared_run_step = super::execute_prepared_static_execution_block_span_run(&mut machine, span_run_contract)
        .unwrap()
        .expect("expected prepared static span to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 4);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 12
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_lookup_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_hit_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 4);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 4);
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_instruction_count(), 4);
    assert_eq!(counters.prepared_static_execution_block_span_max_instruction_count(), 4);
    assert_eq!(counters.prepared_static_execution_block_span_block_count(), 4);
    assert_eq!(counters.prepared_static_execution_block_span_max_block_count(), 4);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_static_span_run_executes_adjacent_multi_op_entries_without_pc_relookup() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[8..10].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 2),
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new(ENTRY_ADDRESS + 4, ArmExecutionMode::Thumb, 2),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution(&mut machine);
    let span_run_contract = super::prepared_static_execution_block_span_run_contract_for_source(
        &machine,
        prepared_static_source,
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(128),
    )
    .expect("expected prepared static span run contract");
    assert_eq!(span_run_contract.span().count(), 2);
    let prepared_run_step = super::execute_prepared_static_execution_block_span_run(&mut machine, span_run_contract)
        .unwrap()
        .expect("expected prepared static multi-op span to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 4);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 12
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_lookup_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_hit_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 2);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 4);
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_instruction_count(), 4);
    assert_eq!(counters.prepared_static_execution_block_span_block_count(), 2);
    assert_eq!(counters.prepared_static_execution_block_span_max_block_count(), 2);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn combined_prepared_import_keeps_mixed_fallthrough_entries_contiguous() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x8010u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x3101u16.to_le_bytes());
    rom_bytes[8..10].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_entries(
        &[
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 2),
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(ENTRY_ADDRESS + 6, ArmExecutionMode::Thumb, 1),
        ],
        &[
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
                ENTRY_ADDRESS + 4,
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
                1,
                EffectGraphMemoryEffectLayout::direct_write(2, 0, 2, 0),
            ),
        ],
    );
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x3456)?;
            register_file.write_register(1, 7)?;
            register_file.write_register(2, STORE_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution(&mut machine);
    let span_run_contract = super::prepared_static_execution_block_span_run_contract_for_source(
        &machine,
        prepared_static_source,
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(128),
    )
    .expect("expected mixed prepared static span run contract");
    assert_eq!(span_run_contract.span().count(), 3);
    let prepared_run_step = super::execute_prepared_static_execution_block_span_run(&mut machine, span_run_contract)
        .unwrap()
        .expect("expected mixed prepared static span to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 4);
    assert_eq!(read_halfword(&machine, STORE_ADDRESS), 0x3456);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 8);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 12
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 3);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 4);
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_instruction_count(), 4);
    assert_eq!(counters.prepared_static_execution_block_span_block_count(), 3);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_static_span_run_allows_terminal_branch_descriptor_instruction() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x2101u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x8810u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x4301u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0xE7FCu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            3,
            EffectGraphMemoryEffectLayout::direct_read(2, 0, 2, 0),
            EffectGraphPreparedExitContract::unconditional_branch(u64::from(ENTRY_ADDRESS + 6), 0xE7FC, u64::from(ENTRY_ADDRESS + 6)),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_halfword(&mut machine, LOAD_BASE_ADDRESS, 0);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, LOAD_BASE_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution(&mut machine);
    let span_run_contract = super::prepared_static_execution_block_span_run_contract_for_source(
        &machine,
        prepared_static_source,
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(128),
    )
    .expect("expected terminal branch prepared static span run contract");
    assert_eq!(span_run_contract.span().count(), 1);
    let prepared_run_step = super::execute_prepared_static_execution_block_span_run(&mut machine, span_run_contract)
        .unwrap()
        .expect("expected terminal branch prepared static span to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 4);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 6
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 4);
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_instruction_count(), 4);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_static_span_run_includes_terminal_branch_as_last_member() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x2101u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x8810u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FDu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_entries(
        &[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            1,
        )],
        &[
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
                ENTRY_ADDRESS + 2,
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
                1,
                EffectGraphMemoryEffectLayout::direct_read(2, 0, 2, 0),
                EffectGraphPreparedExitContract::unconditional_branch(u64::from(ENTRY_ADDRESS + 4), 0xE7FD, u64::from(ENTRY_ADDRESS + 6)),
            ),
        ],
    );
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_halfword(&mut machine, LOAD_BASE_ADDRESS, 0x3344);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, LOAD_BASE_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution(&mut machine);
    let span_run_contract = super::prepared_static_execution_block_span_run_contract_for_source(
        &machine,
        prepared_static_source,
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(128),
    )
    .expect("expected prepared static span run contract");
    assert_eq!(span_run_contract.span().count(), 2);
    let prepared_run_step = super::execute_prepared_static_execution_block_span_run(&mut machine, span_run_contract)
        .unwrap()
        .expect("expected prepared static span with terminal branch to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 3);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x3344);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 6
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 2);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 3);
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_instruction_count(), 3);
    assert_eq!(counters.prepared_static_execution_block_span_block_count(), 2);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_static_span_run_includes_thumb_pop_indirect_branch_as_last_member() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    const TARGET_ADDRESS: u32 = 0x0800_0020;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0xBC70u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xBC02u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x4708u16.to_le_bytes());
    rom_bytes[0x20..0x22].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
                EffectGraphMemoryEffectKind::BlockRead,
                ARM_STACK_POINTER_REGISTER_INDEX as u8,
                (1u16 << 4) | (1u16 << 5) | (1u16 << 6),
                4 | (5 << 4) | (6 << 8),
                4,
                3,
                true,
                false,
                true,
            ),
        ),
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS + 2,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
                EffectGraphMemoryEffectKind::BlockRead,
                ARM_STACK_POINTER_REGISTER_INDEX as u8,
                1u16 << 1,
                1,
                4,
                1,
                true,
                false,
                true,
            ),
            EffectGraphPreparedExitContract::indirect_branch(u64::from(ENTRY_ADDRESS + 4), 0x4708),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_word(&mut machine, LOAD_ADDRESS, 0x1111_1111);
    write_word(&mut machine, LOAD_ADDRESS + 4, 0x2222_2222);
    write_word(&mut machine, LOAD_ADDRESS + 8, 0x3333_3333);
    write_word(&mut machine, LOAD_ADDRESS + 12, TARGET_ADDRESS | 1);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, LOAD_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution(&mut machine);
    let span_run_contract = super::prepared_static_execution_block_span_run_contract_for_source(
        &machine,
        prepared_static_source,
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(128),
    )
    .expect("expected prepared static span run contract");
    assert_eq!(span_run_contract.span().count(), 2);
    let prepared_run_step = super::execute_prepared_static_execution_block_span_run(&mut machine, span_run_contract)
        .unwrap()
        .expect("expected prepared span ending in pop plus indirect branch to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 3);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 0x1111_1111);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 0x2222_2222);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 0x3333_3333);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), TARGET_ADDRESS | 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        TARGET_ADDRESS + 4
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_instruction_count(), 3);
    assert_eq!(counters.prepared_static_execution_block_span_block_count(), 2);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_static_span_run_stops_after_runtime_flushing_member() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const WAITCNT_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_WAITCNT_OFFSET as u32;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8010u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x3101u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_write(2, 0, 2, 0),
        ),
    ]);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        ENTRY_ADDRESS + 2,
        ArmExecutionMode::Thumb,
        1,
    )]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0000_4014)?;
            register_file.write_register(1, 7)?;
            register_file.write_register(2, WAITCNT_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution(&mut machine);
    let span_run_contract = super::prepared_static_execution_block_span_run_contract_for_source(
        &machine,
        prepared_static_source,
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(128),
    )
    .expect("expected prepared static span run contract");
    assert_eq!(span_run_contract.span().count(), 2);
    let prepared_run_step = super::execute_prepared_static_execution_block_span_run(&mut machine, span_run_contract)
        .unwrap()
        .expect("expected prepared static span to execute the runtime-flushing prefix");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert!(prepared_run_step.requires_runtime_flush_after_read());
    assert!(!prepared_run_step.requires_post_instruction_dma_service());
    assert_eq!(read_halfword(&machine, WAITCNT_ADDRESS), 0x4014);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 7);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 6
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_instruction_count(), 1);
    assert_eq!(counters.prepared_static_execution_block_span_block_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn step_flushes_prepared_static_runtime_boundary_before_reusing_quiet_window() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const WAITCNT_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_WAITCNT_OFFSET as u32;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8010u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x3101u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_write(2, 0, 2, 0),
        ),
    ]);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        ENTRY_ADDRESS + 2,
        ArmExecutionMode::Thumb,
        1,
    )]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0000_4014)?;
            register_file.write_register(1, 7)?;
            register_file.write_register(2, WAITCNT_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    machine.step(64).unwrap();

    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(read_halfword(&machine, WAITCNT_ADDRESS), 0x4014);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
    assert_eq!(
        machine.arm7tdmi_prepared_static_runtime_quiet_window_reuse_count(),
        0,
        "the prepared step loop must not reuse a quiet window across a runtime-flushing prepared member"
    );
}

#[test]
fn step_carries_eventless_runtime_proof_from_prepared_entry_to_scalar_fallthrough() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[8..10].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        4,
    )]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let step_outcome = machine.step(64).unwrap();

    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 4);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
    assert_eq!(counters.prepared_static_runtime_batch_flush_count(), 1);
    assert!(u64::from(step_outcome.executed_arm7tdmi_instruction_count()) > counters.prepared_effect_block_entry_execution_instruction_count());
    assert_eq!(machine.arm7tdmi_prepared_static_scalar_runtime_quiet_window_reuse_count(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 12
    );
}

#[test]
fn step_carries_known_prepared_successor_when_span_budget_stops_before_next_member() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const NEXT_PREPARED_ADDRESS: u32 = ENTRY_ADDRESS + 8;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    for instruction_offset in (0..18).step_by(2) {
        rom_bytes[instruction_offset..instruction_offset + 2].copy_from_slice(&0x1C00u16.to_le_bytes());
    }
    rom_bytes[18..20].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 4),
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new(NEXT_PREPARED_ADDRESS, ArmExecutionMode::Thumb, 4),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    let next_prepared_static_source = prepared_static_block_entry_source_for_execution_address(&machine, NEXT_PREPARED_ADDRESS, ArmExecutionMode::Thumb);
    let next_entry_contract = prepared_static_entry_contract_for_source(&machine, next_prepared_static_source, 64);
    machine.record_prepared_static_entry_runtime_cycle_floor_for_entry_contract(&next_entry_contract, 64);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    machine.step(16).unwrap();

    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 4);
    assert_eq!(
        counters.prepared_effect_block_entry_lookup_count(),
        0,
        "the known successor source should be cached without recording a hot-path prepared lookup"
    );
    assert_eq!(machine.arm7tdmi_prepared_static_runtime_quiet_window_reuse_count(), 1);
    assert!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap()
            > NEXT_PREPARED_ADDRESS
    );
}

#[test]
fn eventful_prepared_run_caches_trusted_successor_before_runtime_break() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const NEXT_PREPARED_ADDRESS: u32 = ENTRY_ADDRESS + 2;
    const WAITCNT_ADDRESS: u32 = 0x0400_0000 + GBA_IO_REGISTER_WAITCNT_OFFSET as u32;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8010u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[8..10].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[10..12].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_write(2, 0, 2, 0),
        ),
    ]);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        NEXT_PREPARED_ADDRESS,
        ArmExecutionMode::Thumb,
        4,
    )]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0000_4014)?;
            register_file.write_register(2, WAITCNT_ADDRESS)
        })
        .unwrap();
    let mut current_instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();
    let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
    let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
    let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();
    let mut available_cycles = 64;
    let mut batched_instruction_runtime_quiet_window = GbaMachineLocalQuietWindowProof::default();
    let mut prepared_static_runtime_quiet_window = GbaMachineLocalQuietWindowProof::default();
    let mut batched_prepared_static_runtime_cycle_count = 0;

    let outcome = super::try_execute_prepared_static_foreground_run(
        &mut machine,
        &mut machine_step_outcome,
        &mut arm7tdmi_step_summary,
        &mut runtime_boundary_accumulator,
        super::GbaMachinePreparedStaticForegroundRunState {
            current_instruction_source: &mut current_instruction_source,
            available_cycles: &mut available_cycles,
            batched_instruction_runtime_cycle_count: 0,
            batched_instruction_runtime_quiet_window: &mut batched_instruction_runtime_quiet_window,
            batched_prepared_static_runtime_cycle_count: &mut batched_prepared_static_runtime_cycle_count,
            prepared_static_runtime_quiet_window: &mut prepared_static_runtime_quiet_window,
        },
        crate::GbaMachineStepCollection::Full,
    )
    .unwrap();

    assert_eq!(outcome, super::GbaMachinePreparedStaticForegroundRunOutcome::BreakInstructionLoop);
    assert_eq!(read_halfword(&machine, WAITCNT_ADDRESS), 0x4014);
    assert_eq!(
        machine
            .arm7tdmi_cached_prepared_static_source
            .instruction_address(),
        NEXT_PREPARED_ADDRESS
    );
    assert_eq!(machine.arm7tdmi_cached_prepared_static_source.execution_mode(), ArmExecutionMode::Thumb);
}

#[test]
fn step_carries_known_prepared_successor_when_span_limit_stops_before_next_member() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let span_op_count = super::GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT;
    let successor_prepared_address = ENTRY_ADDRESS + u32::from(span_op_count) * 2;
    let terminal_branch_offset = usize::from(span_op_count + 2) * 2;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    for instruction_offset in (0..terminal_branch_offset).step_by(2) {
        rom_bytes[instruction_offset..instruction_offset + 2].copy_from_slice(&0x1C00u16.to_le_bytes());
    }
    rom_bytes[terminal_branch_offset..terminal_branch_offset + 2].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    let mut prepared_register_entries = Vec::new();
    for prepared_entry_offset in 0..=span_op_count {
        prepared_register_entries.push(GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
            ENTRY_ADDRESS + u32::from(prepared_entry_offset) * 2,
            ArmExecutionMode::Thumb,
            1,
        ));
    }
    machine.import_static_arm7tdmi_prepared_register_entries(&prepared_register_entries);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_static_source = prepared_static_block_entry_source_for_current_execution(&mut machine);
    let span_run_contract = super::prepared_static_execution_block_span_run_contract_for_source(
        &machine,
        prepared_static_source,
        GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(128),
    )
    .expect("expected span-limit prepared static run contract");
    let prepared_run_step = super::execute_prepared_static_execution_block_span_run_after_entry_source_guard(&mut machine, &span_run_contract)
        .unwrap()
        .expect("expected span-limit prepared static run to execute");

    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(
        prepared_run_step
            .active_block_tail_run_step()
            .executed_instruction_count(),
        u32::from(span_op_count)
    );
    assert_eq!(counters.prepared_static_execution_block_span_run_count(), 1);
    let successor_source = prepared_run_step
        .trusted_static_exit()
        .and_then(|trusted_static_exit| trusted_static_exit.successor_source())
        .expect("expected the span-limit run to carry the next prepared source");
    assert_eq!(successor_source.instruction_address(), successor_prepared_address);
}

#[test]
fn prepared_continuation_source_skips_recording_known_suppressed_probe() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[8..10].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        4,
    )]);
    machine.record_prepared_static_execution_block_missing_until_suppressed(ENTRY_ADDRESS, ArmExecutionMode::Thumb);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let instruction_source = super::prepared_static_or_standard_instruction_execution_source_for_current_execution(&mut machine).unwrap();

    assert!(matches!(
        instruction_source,
        GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(_)
    ));
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_lookup_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_hit_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_activation_miss_count(), 0);
    assert_eq!(
        counters.prepared_effect_block_entry_runtime_suppression_reason_counts()
            [GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::ExecutionBlockMissing.index()],
        0
    );
}

#[test]
fn cached_prepared_static_source_is_cleared_when_static_block_store_resets() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x1C00u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        4,
    )]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);

    let instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();
    assert!(matches!(
        instruction_source,
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(_)
    ));
    assert!(!machine.arm7tdmi_cached_prepared_static_source.is_dummy());

    machine.reset_arm7tdmi_rom_block_store();

    let instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();
    assert!(!matches!(
        instruction_source,
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(_)
    ));
    assert!(machine.arm7tdmi_cached_prepared_static_source.is_dummy());
}

#[test]
fn step_carries_eventless_runtime_proof_from_scalar_fallthrough_to_prepared_entry() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const NEXT_PREPARED_ADDRESS: u32 = ENTRY_ADDRESS + 4;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[8..10].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[10..12].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[12..14].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        NEXT_PREPARED_ADDRESS,
        ArmExecutionMode::Thumb,
        4,
    )]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let step_outcome = machine.step(64).unwrap();

    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 4);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
    assert!(u64::from(step_outcome.executed_arm7tdmi_instruction_count()) > counters.prepared_effect_block_entry_execution_instruction_count());
    assert_eq!(machine.arm7tdmi_prepared_static_scalar_runtime_quiet_window_reuse_count(), 1);
    assert_eq!(machine.arm7tdmi_instruction_prepared_static_runtime_quiet_window_reuse_count(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 16
    );
}

#[test]
fn prepared_static_lookup_after_scalar_fallthrough_uses_instruction_step_address() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const NEXT_PREPARED_ADDRESS: u32 = ENTRY_ADDRESS + 2;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[8..10].copy_from_slice(&0x1C00u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        NEXT_PREPARED_ADDRESS,
        ArmExecutionMode::Thumb,
        4,
    )]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0200_0004))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();
    let prepared_source = super::prepared_static_instruction_execution_source_after_instruction_or_carried_cursor(
        &mut machine,
        &instruction_step,
        None,
        super::GbaMachineArm7tdmiPreparedStaticLookupRecording::Silent,
    )
    .unwrap()
    .and_then(GbaMachineArm7tdmiInstructionExecutionSource::prepared_static_block_entry_source)
    .expect("expected prepared source from instruction-step fallthrough");

    assert_eq!(prepared_source.instruction_address(), NEXT_PREPARED_ADDRESS);
    assert_eq!(prepared_source.execution_mode(), ArmExecutionMode::Thumb);
    super::cache_prepared_static_instruction_execution_source(
        &mut machine,
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(prepared_source),
    );
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_lookup_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_hit_count(), 0);
}

#[test]
fn silent_prepared_lookup_after_instruction_suppresses_scalar_singleton() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const NEXT_SCALAR_ADDRESS: u32 = ENTRY_ADDRESS + 2;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        NEXT_SCALAR_ADDRESS,
        ArmExecutionMode::Thumb,
        1,
    )]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_source = super::prepared_static_instruction_execution_source_after_instruction_or_carried_cursor(
        &mut machine,
        &instruction_step,
        None,
        super::GbaMachineArm7tdmiPreparedStaticLookupRecording::Silent,
    )
    .unwrap();

    assert_eq!(prepared_source, None);
    assert!(machine.prepared_static_runtime_is_suppressed_for_execution_address(NEXT_SCALAR_ADDRESS, ArmExecutionMode::Thumb));
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_lookup_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_hit_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_activation_miss_count(), 0);
}

#[test]
fn prepared_lookup_inside_cached_static_block_does_not_record_missing_execution_block() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x1C00u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        ENTRY_ADDRESS,
        ArmExecutionMode::Thumb,
        3,
    )]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    let prepared_source = prepared_static_block_entry_source_for_execution_address(&machine, ENTRY_ADDRESS, ArmExecutionMode::Thumb);
    super::cache_prepared_static_instruction_execution_source(
        &mut machine,
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(prepared_source),
    );

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(instruction_step.instruction_address(), ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_source = super::prepared_static_instruction_execution_source_after_instruction_or_carried_cursor(
        &mut machine,
        &instruction_step,
        None,
        super::GbaMachineArm7tdmiPreparedStaticLookupRecording::RecordMissOnly,
    )
    .unwrap();

    assert_eq!(prepared_source, None);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_lookup_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_activation_miss_count(), 0);
    assert_eq!(
        counters.prepared_effect_block_entry_activation_miss_reason_counts()
            [GbaMachineArm7tdmiPreparedEffectBlockActivationMissReason::ExecutionBlockMissing.index()],
        0
    );
}

#[test]
fn scalar_direct_memory_poll_head_carries_prepared_compare_tail_without_missing_lookup() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const COMPARE_ADDRESS: u32 = ENTRY_ADDRESS + 2;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x28A1u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::direct_read(3, 0, 2, 0),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 4),
                0xD1FC,
                u64::from(ENTRY_ADDRESS + 10),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    write_halfword(&mut machine, LOAD_BASE_ADDRESS, 0x0000);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(3, LOAD_BASE_ADDRESS))
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(instruction_step.instruction_address(), ENTRY_ADDRESS);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_source = super::prepared_static_instruction_execution_source_after_instruction_or_carried_cursor(
        &mut machine,
        &instruction_step,
        None,
        super::GbaMachineArm7tdmiPreparedStaticLookupRecording::RecordMissOnly,
    )
    .unwrap();

    let Some(
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(tail_source)
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTailAfterCurrentExecutionGuard(tail_source),
    ) = prepared_source
    else {
        panic!("expected scalar DirectMemory head to carry a prepared compare tail");
    };
    assert_eq!(tail_source.instruction_address(), COMPARE_ADDRESS);
    assert_eq!(tail_source.execution_mode(), ArmExecutionMode::Thumb);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_lookup_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_activation_miss_count(), 0);
    assert_eq!(
        counters.prepared_effect_block_entry_activation_miss_reason_counts()
            [GbaMachineArm7tdmiPreparedEffectBlockActivationMissReason::ExecutionBlockMissing.index()],
        0
    );
}

#[test]
fn active_tail_direct_safe_run_caps_before_nearby_prepared_entry() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const PREPARED_TAIL_ADDRESS: u32 = ENTRY_ADDRESS + 12;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6001u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x6041u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x6081u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x60C1u16.to_le_bytes());
    rom_bytes[8..10].copy_from_slice(&0x6101u16.to_le_bytes());
    rom_bytes[10..12].copy_from_slice(&0x6141u16.to_le_bytes());
    rom_bytes[12..14].copy_from_slice(&0x6181u16.to_le_bytes());
    rom_bytes[14..16].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .stage_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
            GbaMachineArm7tdmiRomBlockWarmupCandidate::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 8).with_memory_effect_start(),
        )
        .unwrap();
    machine
        .stage_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
            GbaMachineArm7tdmiRomBlockWarmupCandidate::new(PREPARED_TAIL_ADDRESS, ArmExecutionMode::Thumb, 1).with_memory_effect_start(),
        )
        .unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_kind(
        PREPARED_TAIL_ADDRESS,
        ArmExecutionMode::Thumb,
        GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
        1,
    )]);
    machine.clear_active_arm7tdmi_block_cursor();
    let active_tail_cursor = machine
        .activate_arm7tdmi_block_tail_cursor_for_execution(ArmExecutionMode::Thumb, ENTRY_ADDRESS)
        .unwrap()
        .expect("expected active tail cursor");

    let (run_op_count, prepared_instruction_source) =
        super::active_tail_execution::active_tail_run_op_count_capped_before_prepared_entry(&mut machine, active_tail_cursor, 8);

    assert_eq!(run_op_count, 6);
    let prepared_static_source = prepared_instruction_source
        .expect("expected prepared tail source")
        .prepared_static_block_entry_source()
        .expect("expected prepared static source");
    assert_eq!(prepared_static_source.instruction_address(), PREPARED_TAIL_ADDRESS);
    assert_eq!(prepared_static_source.execution_mode(), ArmExecutionMode::Thumb);
}

#[test]
fn active_tail_direct_safe_run_skips_suppressed_nearby_prepared_entry_cap() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const SUPPRESSED_PREPARED_TAIL_ADDRESS: u32 = ENTRY_ADDRESS + 12;
    const RUNNABLE_PREPARED_TAIL_ADDRESS: u32 = ENTRY_ADDRESS + 14;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6001u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x6041u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x6081u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x60C1u16.to_le_bytes());
    rom_bytes[8..10].copy_from_slice(&0x6101u16.to_le_bytes());
    rom_bytes[10..12].copy_from_slice(&0x6141u16.to_le_bytes());
    rom_bytes[12..14].copy_from_slice(&0x6181u16.to_le_bytes());
    rom_bytes[14..16].copy_from_slice(&0x61C1u16.to_le_bytes());
    rom_bytes[16..18].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .stage_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
            GbaMachineArm7tdmiRomBlockWarmupCandidate::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 9).with_memory_effect_start(),
        )
        .unwrap();
    machine
        .stage_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
            GbaMachineArm7tdmiRomBlockWarmupCandidate::new(SUPPRESSED_PREPARED_TAIL_ADDRESS, ArmExecutionMode::Thumb, 2).with_memory_effect_start(),
        )
        .unwrap();
    machine
        .stage_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
            GbaMachineArm7tdmiRomBlockWarmupCandidate::new(RUNNABLE_PREPARED_TAIL_ADDRESS, ArmExecutionMode::Thumb, 1).with_memory_effect_start(),
        )
        .unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_kind(
            SUPPRESSED_PREPARED_TAIL_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
        ),
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_kind(
            RUNNABLE_PREPARED_TAIL_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
        ),
    ]);
    machine.record_prepared_static_execution_block_missing_until_suppressed(SUPPRESSED_PREPARED_TAIL_ADDRESS, ArmExecutionMode::Thumb);
    machine.clear_active_arm7tdmi_block_cursor();
    let active_tail_cursor = machine
        .activate_arm7tdmi_block_tail_cursor_for_execution(ArmExecutionMode::Thumb, ENTRY_ADDRESS)
        .unwrap()
        .expect("expected active tail cursor");

    let (run_op_count, prepared_instruction_source) =
        super::active_tail_execution::active_tail_run_op_count_capped_before_prepared_entry(&mut machine, active_tail_cursor, 8);

    assert_eq!(run_op_count, 7);
    let prepared_static_source = prepared_instruction_source
        .expect("expected runnable prepared tail source")
        .prepared_static_block_entry_source()
        .expect("expected prepared static source");
    assert_eq!(prepared_static_source.instruction_address(), RUNNABLE_PREPARED_TAIL_ADDRESS);
    assert_eq!(prepared_static_source.execution_mode(), ArmExecutionMode::Thumb);
}

#[test]
fn active_tail_direct_safe_run_keeps_run_when_nearby_prepared_entries_are_suppressed() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const FIRST_PREPARED_TAIL_ADDRESS: u32 = ENTRY_ADDRESS + 12;
    const SECOND_PREPARED_TAIL_ADDRESS: u32 = ENTRY_ADDRESS + 14;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6001u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x6041u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x6081u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x60C1u16.to_le_bytes());
    rom_bytes[8..10].copy_from_slice(&0x6101u16.to_le_bytes());
    rom_bytes[10..12].copy_from_slice(&0x6141u16.to_le_bytes());
    rom_bytes[12..14].copy_from_slice(&0x6181u16.to_le_bytes());
    rom_bytes[14..16].copy_from_slice(&0x61C1u16.to_le_bytes());
    rom_bytes[16..18].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .stage_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
            GbaMachineArm7tdmiRomBlockWarmupCandidate::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 9).with_memory_effect_start(),
        )
        .unwrap();
    machine
        .stage_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
            GbaMachineArm7tdmiRomBlockWarmupCandidate::new(FIRST_PREPARED_TAIL_ADDRESS, ArmExecutionMode::Thumb, 2).with_memory_effect_start(),
        )
        .unwrap();
    machine
        .stage_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
            GbaMachineArm7tdmiRomBlockWarmupCandidate::new(SECOND_PREPARED_TAIL_ADDRESS, ArmExecutionMode::Thumb, 1).with_memory_effect_start(),
        )
        .unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_kind(
            FIRST_PREPARED_TAIL_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
        ),
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_kind(
            SECOND_PREPARED_TAIL_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
        ),
    ]);
    machine.record_prepared_static_execution_block_missing_until_suppressed(FIRST_PREPARED_TAIL_ADDRESS, ArmExecutionMode::Thumb);
    machine.record_prepared_static_execution_block_missing_until_suppressed(SECOND_PREPARED_TAIL_ADDRESS, ArmExecutionMode::Thumb);
    machine.clear_active_arm7tdmi_block_cursor();
    let active_tail_cursor = machine
        .activate_arm7tdmi_block_tail_cursor_for_execution(ArmExecutionMode::Thumb, ENTRY_ADDRESS)
        .unwrap()
        .expect("expected active tail cursor");

    let (run_op_count, prepared_instruction_source) =
        super::active_tail_execution::active_tail_run_op_count_capped_before_prepared_entry(&mut machine, active_tail_cursor, 8);

    assert_eq!(run_op_count, 8);
    assert!(prepared_instruction_source.is_none());
}

#[test]
fn active_tail_direct_safe_run_caps_to_suppressed_prepared_poll_tail() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const COMPARE_ADDRESS: u32 = ENTRY_ADDRESS + 2;
    const LOAD_BASE_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x28A1u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x4770u16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .stage_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
            GbaMachineArm7tdmiRomBlockWarmupCandidate::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 4).with_memory_effect_start(),
        )
        .unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::direct_read(3, 0, 2, 0),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 4),
                0xD1FC,
                u64::from(ENTRY_ADDRESS + 10),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);
    machine.import_static_arm7tdmi_prepared_register_entries(&[GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
        COMPARE_ADDRESS,
        ArmExecutionMode::Thumb,
        1,
    )]);
    write_halfword(&mut machine, LOAD_BASE_ADDRESS, 0x0000);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x00A1)?;
            register_file.write_register(3, LOAD_BASE_ADDRESS)
        })
        .unwrap();
    let compare_source = prepared_static_block_entry_source_for_execution_address(&machine, COMPARE_ADDRESS, ArmExecutionMode::Thumb);
    let suppression_source = GbaMachineArm7tdmiPreparedRuntimeSuppressionSource::new(
        GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::PreparedBackendDeclined,
        GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload,
    );
    for _ in 0..8 {
        machine.record_prepared_static_entry_runtime_reject_for_source_with_suppression_source(compare_source, 64, suppression_source);
    }
    assert!(machine.prepared_static_runtime_is_suppressed_for_execution_address(COMPARE_ADDRESS, ArmExecutionMode::Thumb));
    machine.clear_active_arm7tdmi_block_cursor();
    let active_tail_cursor = machine
        .activate_arm7tdmi_block_tail_cursor_for_execution(ArmExecutionMode::Thumb, ENTRY_ADDRESS)
        .unwrap()
        .expect("expected active tail cursor");

    let (run_op_count, prepared_instruction_source) =
        super::active_tail_execution::active_tail_run_op_count_capped_before_prepared_entry(&mut machine, active_tail_cursor, 4);

    assert_eq!(run_op_count, 1);
    let Some(GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(tail_source)) = prepared_instruction_source else {
        panic!("expected suppressed compare tail to become a prepared poll-tail source");
    };
    assert_eq!(tail_source.instruction_address(), COMPARE_ADDRESS);
    assert_eq!(tail_source.execution_mode(), ArmExecutionMode::Thumb);
}

#[test]
fn active_tail_static_prepared_lookup_ignores_unindexed_cursor_handle() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const PREPARED_ADDRESS: u32 = 0x0800_0100;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6001u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x6041u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0x6081u16.to_le_bytes());
    rom_bytes[6..8].copy_from_slice(&0x60C1u16.to_le_bytes());
    rom_bytes[8..10].copy_from_slice(&0x6101u16.to_le_bytes());
    rom_bytes[10..12].copy_from_slice(&0x6141u16.to_le_bytes());
    rom_bytes[12..14].copy_from_slice(&0x6181u16.to_le_bytes());
    rom_bytes[14..16].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .stage_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
            GbaMachineArm7tdmiRomBlockWarmupCandidate::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 8).with_memory_effect_start(),
        )
        .unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_kind(
        PREPARED_ADDRESS,
        ArmExecutionMode::Thumb,
        GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
        1,
    )]);
    let prepared_execution_block_handle = machine.execution_block_handle_for_execution_address(PREPARED_ADDRESS, ArmExecutionMode::Thumb);
    assert!(!prepared_execution_block_handle.is_dummy());
    let prepared_static_source = prepared_static_block_entry_source_for_execution_address(&machine, PREPARED_ADDRESS, ArmExecutionMode::Thumb);
    machine.clear_active_arm7tdmi_block_cursor();
    let mut active_tail_cursor = machine
        .activate_arm7tdmi_block_tail_cursor_for_execution(ArmExecutionMode::Thumb, ENTRY_ADDRESS)
        .unwrap()
        .expect("expected active tail cursor");
    active_tail_cursor.active_block_cursor.header_handle = prepared_execution_block_handle;

    let prepared_instruction_source = super::prepared_static_instruction_execution_source_for_active_tail_cursor(
        &mut machine,
        active_tail_cursor,
        super::GbaMachineArm7tdmiPreparedStaticLookupRecording::Silent,
    );

    assert!(prepared_instruction_source.is_none());
    active_tail_cursor.instruction_address = PREPARED_ADDRESS;
    active_tail_cursor.active_block_cursor.header_handle = ArenaHandle::dummy();
    assert!(!super::prepared_static_instruction_execution_source_matches_active_tail_cursor(
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(prepared_static_source),
        &active_tail_cursor,
    ));
}

#[test]
fn active_tail_cursor_with_direct_memory_head_handle_carries_poll_tail() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const COMPARE_ADDRESS: u32 = ENTRY_ADDRESS + 2;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x28A1u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .stage_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
            GbaMachineArm7tdmiRomBlockWarmupCandidate::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 3).with_memory_effect_start(),
        )
        .unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::direct_read(3, 0, 2, 0),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 4),
                0xD1FC,
                u64::from(ENTRY_ADDRESS + 10),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);
    let head_execution_block_handle = machine.execution_block_handle_for_execution_address(ENTRY_ADDRESS, ArmExecutionMode::Thumb);
    assert!(!head_execution_block_handle.is_dummy());
    machine.clear_active_arm7tdmi_block_cursor();
    let mut active_tail_cursor = machine
        .activate_arm7tdmi_block_tail_cursor_for_execution(ArmExecutionMode::Thumb, ENTRY_ADDRESS)
        .unwrap()
        .expect("expected active tail cursor");
    active_tail_cursor.instruction_address = COMPARE_ADDRESS;
    active_tail_cursor.active_block_cursor.header_handle = head_execution_block_handle;
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_instruction_source = super::prepared_static_instruction_execution_source_for_active_tail_cursor(
        &mut machine,
        active_tail_cursor,
        super::GbaMachineArm7tdmiPreparedStaticLookupRecording::RecordMissOnly,
    );

    let Some(
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(tail_source)
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTailAfterCurrentExecutionGuard(tail_source),
    ) = prepared_instruction_source
    else {
        panic!("expected active-tail cursor to carry the prepared poll tail from its head handle, got {prepared_instruction_source:?}");
    };
    assert_eq!(tail_source.instruction_address(), COMPARE_ADDRESS);
    assert_eq!(tail_source.execution_mode(), ArmExecutionMode::Thumb);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_activation_miss_count(), 0);
}

#[test]
fn active_tail_cursor_inside_decoded_direct_memory_poll_block_carries_poll_tail() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const COMPARE_ADDRESS: u32 = ENTRY_ADDRESS + 2;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x28A1u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .stage_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
            GbaMachineArm7tdmiRomBlockWarmupCandidate::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 3).with_memory_effect_start(),
        )
        .unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::direct_read(3, 0, 2, 0),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 4),
                0xD1FC,
                u64::from(ENTRY_ADDRESS + 10),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);
    machine.clear_active_arm7tdmi_block_cursor();
    let active_tail_cursor = machine
        .activate_arm7tdmi_block_tail_cursor_for_execution(ArmExecutionMode::Thumb, COMPARE_ADDRESS)
        .unwrap()
        .expect("expected active compare-tail cursor");
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_instruction_source = super::prepared_static_instruction_execution_source_for_active_tail_cursor(
        &mut machine,
        active_tail_cursor,
        super::GbaMachineArm7tdmiPreparedStaticLookupRecording::RecordMissOnly,
    );

    let Some(
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(tail_source)
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTailAfterCurrentExecutionGuard(tail_source),
    ) = prepared_instruction_source
    else {
        panic!("expected decoded active-tail cursor to carry the prepared poll tail, got {prepared_instruction_source:?}");
    };
    assert_eq!(tail_source.instruction_address(), COMPARE_ADDRESS);
    assert_eq!(tail_source.execution_mode(), ArmExecutionMode::Thumb);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_activation_miss_count(), 0);
}

#[test]
fn active_tail_direct_memory_poll_tail_reopens_head_execution_block_missing_suppression() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const COMPARE_ADDRESS: u32 = ENTRY_ADDRESS + 2;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x28A1u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .stage_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
            GbaMachineArm7tdmiRomBlockWarmupCandidate::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 3).with_memory_effect_start(),
        )
        .unwrap();
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::direct_read(3, 0, 2, 0),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(ENTRY_ADDRESS + 4),
                0xD1FC,
                u64::from(ENTRY_ADDRESS + 10),
                u64::from(ENTRY_ADDRESS + 4),
            ),
        ),
    ]);
    machine.record_prepared_static_execution_block_missing_until_suppressed(ENTRY_ADDRESS, ArmExecutionMode::Thumb);
    assert!(machine.prepared_static_runtime_is_suppressed_for_execution_address(ENTRY_ADDRESS, ArmExecutionMode::Thumb));
    machine.clear_active_arm7tdmi_block_cursor();
    let active_tail_cursor = machine
        .activate_arm7tdmi_block_tail_cursor_for_execution(ArmExecutionMode::Thumb, COMPARE_ADDRESS)
        .unwrap()
        .expect("expected active compare-tail cursor");
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_instruction_source = super::prepared_static_instruction_execution_source_for_active_tail_cursor(
        &mut machine,
        active_tail_cursor,
        super::GbaMachineArm7tdmiPreparedStaticLookupRecording::RecordMissOnly,
    );

    let Some(
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(tail_source)
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTailAfterCurrentExecutionGuard(tail_source),
    ) = prepared_instruction_source
    else {
        panic!("expected execution-block-missing head suppression to reopen for a prepared DirectMemory poll tail");
    };
    assert_eq!(tail_source.instruction_address(), COMPARE_ADDRESS);
    assert_eq!(tail_source.execution_mode(), ArmExecutionMode::Thumb);
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_activation_miss_count(), 0);
    assert_eq!(
        counters.prepared_direct_memory_poll_tail_lookup_miss_reason_counts()
            [GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason::CompareHeadRuntimeSuppressed.index()],
        0
    );
}

#[test]
fn runtime_safe_active_tail_loop_rechecks_current_cursor_after_prepared_import() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_ADDRESS: u32 = 0x0200_2000;
    const STORE_VALUE: u32 = 0x1234_5678;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6001u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x6001u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, STORE_ADDRESS)?;
            register_file.write_register(1, STORE_VALUE)
        })
        .unwrap();
    let active_tail_cursor = machine
        .activate_arm7tdmi_block_tail_cursor_for_execution(ArmExecutionMode::Thumb, ENTRY_ADDRESS)
        .unwrap()
        .expect("expected active tail cursor before prepared import");
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::direct_write(2, 0, 2, 0),
        ),
    ]);
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();
    let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
    let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
    let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();
    let mut available_cycles = 64;
    let mut batched_cycle_count = 0;
    let mut quiet_window = GbaMachineLocalQuietWindowProof::default();
    let instruction_runtime_window = GbaMachineInstructionRuntimeWindow::new(&mut batched_cycle_count, 0, &mut quiet_window);

    let next_source = super::active_tail_execution::execute_runtime_safe_active_block_tail_loop(
        &mut machine,
        &mut machine_step_outcome,
        &mut arm7tdmi_step_summary,
        &mut runtime_boundary_accumulator,
        &mut available_cycles,
        instruction_runtime_window,
        crate::GbaMachineStepCollection::Full,
        active_tail_cursor,
        2,
        false,
    )
    .unwrap()
    .expect("expected prepared source at current active-tail cursor");

    let prepared_source = next_source
        .prepared_static_block_entry_source()
        .expect("expected current active-tail cursor to switch to prepared source");
    assert_eq!(prepared_source.instruction_address(), ENTRY_ADDRESS);
    assert_eq!(prepared_source.op_count(), 2);
    assert_eq!(arm7tdmi_step_summary.executed_instruction_count, 0);
    assert_eq!(machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
}

#[test]
fn step_uses_prepared_direct_memory_imported_from_direct_safe_warmup() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const STORE_ADDRESS: u32 = 0x0200_2000;
    const STORE_VALUE: u32 = 0xCAFE_BABE;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x6001u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0x6001u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine
        .stage_and_import_arm7tdmi_rom_block_cache_for_execution_candidate(
            GbaMachineArm7tdmiRomBlockWarmupCandidate::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 2).with_memory_effect_start(),
        )
        .unwrap();
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, STORE_ADDRESS)?;
            register_file.write_register(1, STORE_VALUE)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    machine.step(64).unwrap();

    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(read_word(&machine, STORE_ADDRESS), STORE_VALUE);
    assert_eq!(machine.arm7tdmi_direct_safe_memory_plan_execution_count(), 0);
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 2);
    assert_eq!(
        counters.prepared_effect_block_entry_execution_class_counts()[GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory.index()],
        1
    );
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ENTRY_ADDRESS + 8
    );
}

#[test]
fn step_intercepts_carried_active_tail_with_prepared_tail_pop_program_counter_entry() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const TAIL_ADDRESS: u32 = ENTRY_ADDRESS + 2;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    const TARGET_ADDRESS: u32 = 0x0800_0020;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xBD00u16.to_le_bytes());
    rom_bytes[0x20..0x22].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            TAIL_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
                EffectGraphMemoryEffectKind::BlockRead,
                ARM_STACK_POINTER_REGISTER_INDEX as u8,
                1u16 << ARM_PROGRAM_COUNTER_REGISTER_INDEX,
                u64::from(ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8),
                4,
                1,
                true,
                false,
                true,
            ),
        ),
    ]);
    write_word(&mut machine, LOAD_ADDRESS, TARGET_ADDRESS | 1);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, LOAD_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    machine.step(64).unwrap();

    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        TARGET_ADDRESS + 4
    );
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_count(), 1);
    assert_eq!(counters.prepared_effect_block_payload_block_transfer_byte_count(), 4);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
}

#[test]
fn prepared_source_does_not_lazily_import_thumb_pop_program_counter_entry() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const TAIL_ADDRESS: u32 = ENTRY_ADDRESS + 2;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    const TARGET_ADDRESS: u32 = 0x0800_0020;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xBD00u16.to_le_bytes());
    rom_bytes[0x20..0x22].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    write_word(&mut machine, LOAD_ADDRESS, TARGET_ADDRESS | 1);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, TAIL_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, LOAD_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();

    assert!(!matches!(
        instruction_source,
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(_)
    ));
    assert_eq!(
        machine
            .prepared_memory_entry_for_execution_address(TAIL_ADDRESS, ArmExecutionMode::Thumb)
            .op_count(),
        0
    );
}

#[test]
fn prepared_source_does_not_lazily_import_thumb_pop_low_register_entry() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const TAIL_ADDRESS: u32 = ENTRY_ADDRESS + 2;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xBC70u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    write_word(&mut machine, LOAD_ADDRESS, 0x1122_3344);
    write_word(&mut machine, LOAD_ADDRESS + 4, 0x5566_7788);
    write_word(&mut machine, LOAD_ADDRESS + 8, 0x99AA_BBCC);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, TAIL_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, LOAD_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();

    assert!(!matches!(
        instruction_source,
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(_)
    ));
    assert_eq!(
        machine
            .prepared_memory_entry_for_execution_address(TAIL_ADDRESS, ArmExecutionMode::Thumb)
            .op_count(),
        0
    );
}

#[test]
fn prepared_source_does_not_lazily_import_thumb_push_entry() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const TAIL_ADDRESS: u32 = ENTRY_ADDRESS + 2;
    const STACK_END_ADDRESS: u32 = 0x0200_200A;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xB510u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, TAIL_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(4, 0x1122_3344)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, 0x5566_7788)?;
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, STACK_END_ADDRESS)
        })
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();

    assert!(!matches!(
        instruction_source,
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(_)
    ));
    assert_eq!(
        machine
            .prepared_memory_entry_for_execution_address(TAIL_ADDRESS, ArmExecutionMode::Thumb)
            .op_count(),
        0
    );
}

#[test]
fn prepared_source_does_not_lazily_import_thumb_load_multiple_base_in_list_entry() {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    const TAIL_ADDRESS: u32 = ENTRY_ADDRESS + 2;
    const LOAD_ADDRESS: u32 = 0x0200_2000;
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xC903u16.to_le_bytes());
    rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    write_word(&mut machine, LOAD_ADDRESS, 0x1122_3344);
    write_word(&mut machine, LOAD_ADDRESS + 4, 0x5566_7788);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, TAIL_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(1, LOAD_ADDRESS))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let instruction_source = arm7tdmi_instruction_execution_source_for_current_execution(&mut machine).unwrap();

    assert!(!matches!(
        instruction_source,
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(_)
    ));
    assert_eq!(
        machine
            .prepared_memory_entry_for_execution_address(TAIL_ADDRESS, ArmExecutionMode::Thumb)
            .op_count(),
        0
    );
}

#[test]
fn non_prebatchable_instruction_source_skips_runtime_quiet_window_query() {
    let mut machine = GbaMachine::new().unwrap();
    let mut cached_quiet_window = GbaMachineLocalQuietWindowProof::default();
    let mut batched_cycle_count = 0;
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let skipped_quiet_window = GbaMachineInstructionRuntimeWindow::new(&mut batched_cycle_count, 0, &mut cached_quiet_window)
        .open_quiet_window(&mut machine, 8, false)
        .unwrap();

    assert_eq!(skipped_quiet_window, None);
    assert_eq!(cached_quiet_window, GbaMachineLocalQuietWindowProof::default());
    assert_eq!(
        machine
            .arm7tdmi_performance_counters()
            .runtime_quiet_window_query_count(),
        0
    );

    cached_quiet_window = GbaMachineLocalQuietWindowProof::capped_by_request(5);
    batched_cycle_count = 3;
    let carried_quiet_window = GbaMachineInstructionRuntimeWindow::new(&mut batched_cycle_count, 0, &mut cached_quiet_window)
        .open_quiet_window(&mut machine, 8, false)
        .unwrap();

    assert_eq!(carried_quiet_window, Some(cached_quiet_window));
    assert_eq!(
        machine
            .arm7tdmi_performance_counters()
            .runtime_quiet_window_query_count(),
        0
    );

    batched_cycle_count = 0;
    let reused_quiet_window = GbaMachineInstructionRuntimeWindow::new(&mut batched_cycle_count, 0, &mut cached_quiet_window)
        .open_quiet_window(&mut machine, 8, true)
        .unwrap();

    assert_eq!(reused_quiet_window, Some(GbaMachineLocalQuietWindowProof::capped_by_request(5)));
    assert_eq!(
        machine
            .arm7tdmi_performance_counters()
            .runtime_quiet_window_query_count(),
        0
    );

    cached_quiet_window = GbaMachineLocalQuietWindowProof::default();
    let queried_quiet_window = GbaMachineInstructionRuntimeWindow::new(&mut batched_cycle_count, 0, &mut cached_quiet_window)
        .open_quiet_window(&mut machine, 8, true)
        .unwrap();

    assert!(queried_quiet_window.is_some());
    assert_eq!(
        machine
            .arm7tdmi_performance_counters()
            .runtime_quiet_window_query_count(),
        1
    );
}

#[test]
fn runtime_quiet_window_proof_can_be_carried_between_windows() {
    let mut machine = GbaMachine::new().unwrap();
    let mut prepared_quiet_window = GbaMachineLocalQuietWindowProof::default();
    let mut prepared_batched_cycle_count = 0;
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let carried_quiet_window = {
        let mut prepared_runtime_window = GbaMachineInstructionRuntimeWindow::new(&mut prepared_batched_cycle_count, 0, &mut prepared_quiet_window);
        let queried_quiet_window = prepared_runtime_window
            .open_quiet_window(&mut machine, 8, true)
            .unwrap()
            .unwrap();

        assert_eq!(prepared_runtime_window.quiet_window(), queried_quiet_window);
        prepared_runtime_window.quiet_window()
    };

    assert_eq!(
        machine
            .arm7tdmi_performance_counters()
            .runtime_quiet_window_query_count(),
        1
    );

    let mut instruction_quiet_window = carried_quiet_window;
    let mut instruction_batched_cycle_count = 0;
    let reused_quiet_window = GbaMachineInstructionRuntimeWindow::new(&mut instruction_batched_cycle_count, 0, &mut instruction_quiet_window)
        .open_quiet_window(&mut machine, 8, true)
        .unwrap();

    assert_eq!(reused_quiet_window, Some(carried_quiet_window));
    assert_eq!(
        machine
            .arm7tdmi_performance_counters()
            .runtime_quiet_window_query_count(),
        1
    );
}

#[test]
fn runtime_window_can_continue_before_eventful_deadline() {
    let mut cached_quiet_window =
        GbaMachineLocalQuietWindowProof::stopped_by_boundary(GbaMachineRuntimeBoundary::new(8, GbaMachineRuntimeBoundaryReason::PpuPhaseEdge));
    let mut batched_cycle_count = 5;
    let runtime_window = GbaMachineInstructionRuntimeWindow::new(&mut batched_cycle_count, 8, &mut cached_quiet_window);

    assert!(runtime_window.has_remaining_cycle_budget(3));
    assert!(!runtime_window.has_remaining_cycle_budget(0));
}

#[test]
fn branch_sources_can_carry_runtime_proofs_without_batching_or_skipping_dma() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let arm_branch_to_next_instruction = 0xEA00_0000;
    write_word(&mut machine, instruction_address, arm_branch_to_next_instruction);
    initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(instruction_source_can_carry_runtime_quiet_window(
        instruction_source,
        cached_decoded_instruction
    ));
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn thumb_load_sources_do_not_carry_runtime_proofs() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let thumb_halfword_load = 0x89D1;
    write_halfword(&mut machine, instruction_address, thumb_halfword_load);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window(
        instruction_source,
        cached_decoded_instruction
    ));
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn thumb_store_sources_do_not_carry_runtime_proofs() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let thumb_byte_store = 0x71D1;
    write_halfword(&mut machine, instruction_address, thumb_byte_store);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window(
        instruction_source,
        cached_decoded_instruction
    ));
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn thumb_store_sources_can_carry_runtime_proofs_with_direct_safe_region_facts() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let store_address = 0x0200_2000;
    let thumb_word_store = 0x6001;
    write_halfword(&mut machine, instruction_address, thumb_word_store);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, store_address)?;
            register_file.write_register(1, 0x1234_5678)
        })
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window(
        instruction_source,
        cached_decoded_instruction
    ));
    assert!(instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn thumb_store_sources_keep_mmio_stores_on_generic_runtime_path() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let thumb_word_store = 0x6001;
    write_halfword(&mut machine, instruction_address, thumb_word_store);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, GBA_IO_START_ADDRESS)?;
            register_file.write_register(1, 0x1234_5678)
        })
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
}

#[test]
fn thumb_waitcnt_store_sources_can_carry_runtime_proofs_without_batching_or_skipping_dma() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let waitcnt_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET);
    let thumb_halfword_store = 0x8001;
    write_halfword(&mut machine, instruction_address, thumb_halfword_store);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, waitcnt_address)?;
            register_file.write_register(1, 0x0414)
        })
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window(
        instruction_source,
        cached_decoded_instruction
    ));
    assert!(!instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
    assert!(instruction_source_can_carry_runtime_quiet_window_with_safe_io_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn unaligned_thumb_waitcnt_store_sources_can_carry_runtime_proofs_without_batching_or_skipping_dma() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let waitcnt_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET) + 1;
    let thumb_halfword_store = 0x8001;
    write_halfword(&mut machine, instruction_address, thumb_halfword_store);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, waitcnt_address)?;
            register_file.write_register(1, 0x0414)
        })
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(instruction_source_can_carry_runtime_quiet_window_with_safe_io_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
}

#[test]
fn thumb_timer_halfword_store_sources_can_carry_runtime_proofs_with_timer_fence() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let timer_control_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_TM0CNT_HI_OFFSET);
    let thumb_halfword_store = 0x8001;
    write_halfword(&mut machine, instruction_address, thumb_halfword_store);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, timer_control_address)?;
            register_file.write_register(1, 0x00C0)
        })
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
    assert!(instruction_source_can_carry_runtime_quiet_window_with_safe_io_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn thumb_timer_word_store_sources_can_carry_runtime_proofs_with_timer_fence() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let timer_reload_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_TM0CNT_LO_OFFSET);
    let thumb_word_store = 0x6001;
    write_halfword(&mut machine, instruction_address, thumb_word_store);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, timer_reload_address)?;
            register_file.write_register(1, 0x00C0_FFFE)
        })
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
    assert!(instruction_source_can_carry_runtime_quiet_window_with_safe_io_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn thumb_audio_halfword_store_sources_can_carry_runtime_proofs_with_audio_replay_fence() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let sound_control_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET);
    let thumb_halfword_store = 0x8001;
    write_halfword(&mut machine, instruction_address, thumb_halfword_store);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, sound_control_address)?;
            register_file.write_register(1, 0xF0C0)
        })
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
    assert!(instruction_source_can_carry_runtime_quiet_window_with_safe_io_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn thumb_audio_word_store_sources_can_carry_runtime_proofs_with_audio_replay_fence() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let sound_control_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET);
    let thumb_word_store = 0x6001;
    write_halfword(&mut machine, instruction_address, thumb_word_store);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, sound_control_address)?;
            register_file.write_register(1, 0x0201_0077)
        })
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
    assert!(instruction_source_can_carry_runtime_quiet_window_with_safe_io_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn thumb_interrupt_store_sources_can_carry_runtime_proofs_when_they_leave_no_serviceable_irq() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let interrupt_enable_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET);
    let thumb_halfword_store = 0x8001;
    write_halfword(&mut machine, instruction_address, thumb_halfword_store);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, interrupt_enable_address)?;
            register_file.write_register(1, 0x0001)
        })
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(instruction_source_can_carry_runtime_quiet_window_with_safe_io_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn unaligned_thumb_interrupt_store_sources_can_carry_runtime_proofs_when_they_leave_no_serviceable_irq() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let interrupt_enable_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET) + 1;
    let thumb_halfword_store = 0x8001;
    write_halfword(&mut machine, instruction_address, thumb_halfword_store);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, interrupt_enable_address)?;
            register_file.write_register(1, 0x0001)
        })
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(instruction_source_can_carry_runtime_quiet_window_with_safe_io_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
}

#[test]
fn thumb_interrupt_store_sources_stay_generic_when_they_enable_a_pending_irq() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let interrupt_enable_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET);
    let thumb_halfword_store = 0x8001;
    write_halfword(&mut machine, instruction_address, thumb_halfword_store);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            request_interrupt(register_bank, GbaInterruptKind::VBlank);
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, interrupt_enable_address)?;
            register_file.write_register(1, GbaInterruptKind::VBlank.bit_mask().into())
        })
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window_with_safe_io_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
}

#[test]
fn thumb_dma_setup_halfword_store_sources_can_carry_runtime_proofs_with_dma_setup_fence() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let dma3_source_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_DMA3SAD_LO_OFFSET);
    let thumb_halfword_store = 0x8001;
    write_halfword(&mut machine, instruction_address, thumb_halfword_store);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, dma3_source_address)?;
            register_file.write_register(1, 0x1234)
        })
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(instruction_source_can_carry_runtime_quiet_window_with_safe_io_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn thumb_dma_immediate_control_store_sources_can_carry_runtime_proofs_without_skipping_dma() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let dma3_control_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_DMA3CNT_HI_OFFSET);
    let thumb_halfword_store = 0x8001;
    write_halfword(&mut machine, instruction_address, thumb_halfword_store);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, dma3_control_address)?;
            register_file.write_register(1, 0x8000)
        })
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(instruction_source_can_carry_runtime_quiet_window_with_safe_io_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn thumb_event_dma_control_store_sources_stay_generic_until_the_runtime_fence_can_service_them() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let dma1_control_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_DMA1CNT_HI_OFFSET);
    let thumb_halfword_store = 0x8001;
    write_halfword(&mut machine, instruction_address, thumb_halfword_store);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, dma1_control_address)?;
            register_file.write_register(1, 0xA260)
        })
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window_with_safe_io_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
}

#[test]
fn thumb_dma_store_sources_stay_generic_when_dma_is_already_pending() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let dma3_count_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_DMA3CNT_LO_OFFSET);
    let thumb_halfword_store = 0x8001;
    write_halfword(&mut machine, instruction_address, thumb_halfword_store);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .dma_controller
                .write_transfer_unit_count(register_bank, GbaDmaChannelId::Dma3, 1)?;
            machine
                .dma_controller
                .write_control(register_bank, GbaDmaChannelId::Dma3, 0x8000)
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, dma3_count_address)?;
            register_file.write_register(1, 4)
        })
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window_with_safe_io_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
}

#[test]
fn thumb_dma_count_control_word_store_sources_can_carry_runtime_proofs_without_skipping_dma() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let dma3_count_control_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_DMA3CNT_LO_OFFSET);
    let thumb_word_store = 0x6001;
    write_halfword(&mut machine, instruction_address, thumb_word_store);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, dma3_count_control_address)?;
            register_file.write_register(1, 0x8000_0044)
        })
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(instruction_source_can_carry_runtime_quiet_window_with_safe_io_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn thumb_dma_setup_word_store_sources_can_carry_runtime_proofs_with_dma_setup_fence() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let dma3_source_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_DMA3SAD_LO_OFFSET);
    let thumb_word_store = 0x6001;
    write_halfword(&mut machine, instruction_address, thumb_word_store);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, dma3_source_address)?;
            register_file.write_register(1, 0x0600_0000)
        })
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(instruction_source_can_carry_runtime_quiet_window_with_safe_io_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn arm_load_sources_do_not_carry_runtime_proofs() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let arm_word_load = 0xE590_1000;
    write_word(&mut machine, instruction_address, arm_word_load);
    initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window(
        instruction_source,
        cached_decoded_instruction
    ));
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn arm_store_sources_can_carry_runtime_proofs_with_direct_safe_region_facts() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let store_address = 0x0200_2000;
    let arm_word_store = 0xE580_1000;
    write_word(&mut machine, instruction_address, arm_word_store);
    initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, store_address)?;
            register_file.write_register(1, 0x1234_5678)
        })
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window(
        instruction_source,
        cached_decoded_instruction
    ));
    assert!(instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn unaligned_arm_store_sources_can_carry_runtime_proofs_with_direct_safe_region_facts() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let store_address = 0x0200_2001;
    let arm_word_store = 0xE580_1000;
    write_word(&mut machine, instruction_address, arm_word_store);
    initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, store_address)?;
            register_file.write_register(1, 0x1234_5678)
        })
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
}

#[test]
fn conditional_arm_store_sources_do_not_carry_direct_safe_runtime_proofs_when_condition_fails() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let store_address = 0x0200_2000;
    let arm_ne_word_store = 0x1580_1000;
    write_word(&mut machine, instruction_address, arm_ne_word_store);
    initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_zero(true);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, store_address)?;
            register_file.write_register(1, 0x1234_5678)
        })
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
}

#[test]
fn arm_store_sources_do_not_carry_direct_safe_runtime_proofs_with_program_counter_base() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let arm_program_counter_base_store = 0xE58F_1000;
    write_word(&mut machine, instruction_address, arm_program_counter_base_store);
    initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(1, 0x1234_5678))
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
}

#[test]
fn arm_halfword_store_sources_can_carry_runtime_proofs_with_direct_safe_region_facts() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let store_address = 0x0200_2000;
    let arm_halfword_store = 0xE1C0_10B0;
    write_word(&mut machine, instruction_address, arm_halfword_store);
    initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, store_address)?;
            register_file.write_register(1, 0x1234)
        })
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window(
        instruction_source,
        cached_decoded_instruction
    ));
    assert!(instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn unaligned_arm_halfword_store_sources_can_carry_runtime_proofs_with_direct_safe_region_facts() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let store_address = 0x0200_2001;
    let arm_halfword_store = 0xE1C0_10B0;
    write_word(&mut machine, instruction_address, arm_halfword_store);
    initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, store_address)?;
            register_file.write_register(1, 0x1234)
        })
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
}

#[test]
fn arm_program_counter_load_sources_do_not_carry_runtime_proofs() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let arm_program_counter_load = 0xE590_F000;
    write_word(&mut machine, instruction_address, arm_program_counter_load);
    initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window(
        instruction_source,
        cached_decoded_instruction
    ));
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn arm_halfword_load_sources_do_not_carry_runtime_proofs() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let arm_halfword_load = 0xE1D0_10F0;
    write_word(&mut machine, instruction_address, arm_halfword_load);
    initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window(
        instruction_source,
        cached_decoded_instruction
    ));
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn arm_block_load_sources_do_not_carry_runtime_proofs() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let arm_load_multiple = 0xE890_0006;
    write_word(&mut machine, instruction_address, arm_load_multiple);
    initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window(
        instruction_source,
        cached_decoded_instruction
    ));
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn arm_block_store_sources_can_carry_runtime_proofs_with_direct_safe_region_facts() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let store_address = 0x0200_2000;
    let arm_store_multiple = 0xE880_0006;
    write_word(&mut machine, instruction_address, arm_store_multiple);
    initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(0, store_address))
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window(
        instruction_source,
        cached_decoded_instruction
    ));
    assert!(instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn arm_block_store_sources_keep_mmio_stores_on_generic_runtime_path() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let store_address = 0x0400_0000;
    let arm_store_multiple = 0xE880_0006;
    write_word(&mut machine, instruction_address, arm_store_multiple);
    initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(0, store_address))
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn thumb_block_load_sources_do_not_carry_runtime_proofs() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let thumb_pop_no_program_counter = 0xBC10;
    write_halfword(&mut machine, instruction_address, thumb_pop_no_program_counter);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window(
        instruction_source,
        cached_decoded_instruction
    ));
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn thumb_block_store_sources_do_not_carry_runtime_proofs() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let thumb_push_link_register = 0xB510;
    write_halfword(&mut machine, instruction_address, thumb_push_link_register);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window(
        instruction_source,
        cached_decoded_instruction
    ));
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn thumb_block_store_sources_can_carry_runtime_proofs_with_direct_safe_region_facts() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let stack_pointer = 0x0200_2008;
    let thumb_push_link_register = 0xB510;
    write_halfword(&mut machine, instruction_address, thumb_push_link_register);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, stack_pointer))
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window(
        instruction_source,
        cached_decoded_instruction
    ));
    assert!(instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn thumb_block_store_sources_keep_mmio_stores_on_generic_runtime_path() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let stack_pointer = GBA_IO_START_ADDRESS + 8;
    let thumb_push_link_register = 0xB510;
    write_halfword(&mut machine, instruction_address, thumb_push_link_register);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, stack_pointer))
        .unwrap();

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store(&machine, instruction_source, cached_decoded_instruction).unwrap());
}

#[test]
fn thumb_block_program_counter_load_sources_do_not_carry_runtime_proofs() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let thumb_pop_program_counter = 0xBD00;
    write_halfword(&mut machine, instruction_address, thumb_pop_program_counter);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(!instruction_source_can_carry_runtime_quiet_window(
        instruction_source,
        cached_decoded_instruction
    ));
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn thumb_register_control_transfer_sources_can_carry_runtime_proofs_without_batching_or_skipping_dma() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1000;
    let thumb_branch_exchange_link_register = 0x4770;
    write_halfword(&mut machine, instruction_address, thumb_branch_exchange_link_register);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, instruction_address);

    let cached_decoded_instruction = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::Standard;

    assert!(instruction_source_can_carry_runtime_quiet_window(
        instruction_source,
        cached_decoded_instruction
    ));
    assert!(!instruction_source_is_runtime_prebatchable(instruction_source, cached_decoded_instruction));
    assert!(!instruction_source_is_dma_quiet(instruction_source, cached_decoded_instruction));
}

#[test]
fn irq_entry_deadline_cycle_consume_uses_scheduler_proof_without_requery() {
    let mut machine = GbaMachine::new().unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);
    let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
    let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
    let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();
    let mut available_cycles = 3;

    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();
    consume_cycles_until_irq_entry_deadline_if_due(
        &mut machine,
        &mut machine_step_outcome,
        &mut arm7tdmi_step_summary,
        &mut runtime_boundary_accumulator,
        &mut available_cycles,
        crate::GbaMachineStepCollection::Full,
    )
    .unwrap();

    let performance_counters = machine.arm7tdmi_performance_counters();
    assert_eq!(available_cycles, 0);
    assert_eq!(arm7tdmi_step_summary.machine_active_cycle_count, 3);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(0));
    assert_eq!(performance_counters.runtime_quiet_window_query_count(), 0);
    assert_eq!(performance_counters.generic_runtime_flush_count(), 0);
    assert_eq!(performance_counters.proven_eventless_runtime_flush_count(), 1);
}

#[test]
fn irq_entry_deadline_cycle_consume_drains_due_live_boundary_without_requery() {
    let mut machine = GbaMachine::new().unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);
    let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
    machine
        .ppu_controller
        .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count - 1)
        .unwrap();
    let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
    let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
    let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();
    let mut available_cycles = 3;

    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();
    consume_cycles_until_irq_entry_deadline_if_due(
        &mut machine,
        &mut machine_step_outcome,
        &mut arm7tdmi_step_summary,
        &mut runtime_boundary_accumulator,
        &mut available_cycles,
        crate::GbaMachineStepCollection::Full,
    )
    .unwrap();

    let performance_counters = machine.arm7tdmi_performance_counters();
    assert_eq!(available_cycles, 0);
    assert_eq!(performance_counters.proven_eventless_runtime_flush_count(), 0);
    assert_eq!(performance_counters.generic_runtime_flush_count(), 1);
    assert_eq!(performance_counters.runtime_quiet_window_query_count(), 0);
    assert_eq!(performance_counters.exact_runtime_boundary_cycle_count(), 1);
    assert_eq!(
        machine_step_outcome
            .runtime_boundary_diagnostics()
            .reason_counts()[GbaMachineRuntimeBoundaryDiagnosticReason::PpuPhaseEdge.index()],
        1
    );
}

#[test]
fn overrun_quiet_window_rejects_earlier_irq_entry_deadline() {
    let mut machine = GbaMachine::new().unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(1);

    let overrun_quiet_window = overrun_runtime_quiet_window_without_audio_replay(&mut machine, 2).unwrap();

    assert_eq!(overrun_quiet_window, None);
}

#[test]
fn overrun_quiet_window_carries_eventful_boundaries_without_requery() {
    let mut machine = GbaMachine::new().unwrap();
    let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
    machine
        .ppu_controller
        .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count - 1)
        .unwrap();
    let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
    let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
    let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();

    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();
    service_overrun_runtime_step_cycles(
        &mut machine,
        &mut machine_step_outcome,
        &mut arm7tdmi_step_summary,
        &mut runtime_boundary_accumulator,
        2,
        crate::GbaMachineStepCollection::Full,
    )
    .unwrap();

    let performance_counters = machine.arm7tdmi_performance_counters();
    assert_eq!(performance_counters.runtime_quiet_window_query_count(), 0);
    assert_eq!(performance_counters.generic_runtime_flush_count(), 0);
    assert_eq!(performance_counters.proven_exact_boundary_runtime_flush_count(), 1);
    assert_eq!(
        machine_step_outcome
            .runtime_boundary_diagnostics()
            .reason_counts()[GbaMachineRuntimeBoundaryDiagnosticReason::PpuPhaseEdge.index()],
        1
    );
}

#[test]
fn one_cycle_instruction_runtime_boundary_reuses_proven_window_without_requery() {
    let mut machine = GbaMachine::new().unwrap();
    let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
    machine
        .ppu_controller
        .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count - 1)
        .unwrap();
    let mut proven_quiet_window = machine_local_runtime_quiet_window(&mut machine, 1).unwrap();
    let instruction_step = test_instruction_step(1);
    let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
    let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
    let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();

    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();
    service_instruction_runtime_boundaries(
        &mut machine,
        &mut machine_step_outcome,
        &mut arm7tdmi_step_summary,
        &mut runtime_boundary_accumulator,
        &instruction_step,
        None,
        None,
        1,
        None,
        crate::GbaMachineStepCollection::Full,
        Some(&mut proven_quiet_window),
    )
    .unwrap();

    let performance_counters = machine.arm7tdmi_performance_counters();
    assert_eq!(performance_counters.runtime_quiet_window_query_count(), 0);
    assert_eq!(performance_counters.generic_runtime_flush_count(), 0);
    assert_eq!(performance_counters.proven_exact_boundary_runtime_flush_count(), 1);
    assert_eq!(performance_counters.exact_runtime_boundary_cycle_count(), 1);
    assert_eq!(
        machine_step_outcome
            .runtime_boundary_diagnostics()
            .reason_counts()[GbaMachineRuntimeBoundaryDiagnosticReason::PpuPhaseEdge.index()],
        1
    );
}

#[test]
fn instruction_runtime_boundary_requeries_after_post_instruction_dma() {
    let mut machine = GbaMachine::new().unwrap();
    let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
    machine
        .ppu_controller
        .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count - 1)
        .unwrap();
    let mut proven_quiet_window = machine_local_runtime_quiet_window(&mut machine, 1).unwrap();
    let instruction_step = test_instruction_step(1);
    let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
    let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
    let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();

    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();
    service_instruction_runtime_boundaries(
        &mut machine,
        &mut machine_step_outcome,
        &mut arm7tdmi_step_summary,
        &mut runtime_boundary_accumulator,
        &instruction_step,
        Some(DecodedHandlerKind::ThumbBranch),
        None,
        1,
        Some(GbaMachineDmaServiceSummary::new(1, true)),
        crate::GbaMachineStepCollection::Full,
        Some(&mut proven_quiet_window),
    )
    .unwrap();

    let performance_counters = machine.arm7tdmi_performance_counters();
    assert_eq!(performance_counters.proven_exact_boundary_runtime_flush_count(), 0);
    assert_eq!(performance_counters.generic_runtime_flush_count(), 1);
    assert_eq!(performance_counters.generic_runtime_flush_without_proof_count(), 1);
    assert_eq!(performance_counters.generic_runtime_flush_after_post_instruction_dma_count(), 1);
    assert_eq!(performance_counters.generic_runtime_flush_after_post_instruction_dma_with_proof_count(), 1);
    assert_eq!(performance_counters.generic_runtime_flush_after_post_instruction_dma_without_proof_count(), 0);
    assert_eq!(
        performance_counters.generic_runtime_flush_without_proof_handler_counts()[GbaMachineArm7tdmiPerformanceHandlerKind::ThumbBranch.index()],
        0
    );
    assert_eq!(performance_counters.runtime_quiet_window_query_count(), 1);
    assert_eq!(performance_counters.exact_runtime_boundary_cycle_count(), 1);
}

#[test]
fn replay_gate_allows_replay_safe_post_instruction_dma_work() {
    let mut machine = build_sound1_restart_halfword_store_test_machine();
    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert!(instruction_audio_mmio_replay_is_allowed(
        &instruction_step,
        GbaMachineDmaServiceSummary::new(1, true),
    ));
}

#[test]
fn replay_gate_blocks_replay_unsafe_post_instruction_dma_work() {
    let mut machine = build_sound1_restart_halfword_store_test_machine();
    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert!(!instruction_audio_mmio_replay_is_allowed(
        &instruction_step,
        GbaMachineDmaServiceSummary::new(1, false),
    ));
}

#[test]
fn dma_service_can_skip_shape_diagnostics_while_counting_transfers() {
    let mut machine = build_sound1_restart_halfword_store_test_machine();
    let waitcnt_dma_source_address = 0x0200_1C10;
    let waitcnt_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET);

    write_word(&mut machine, waitcnt_dma_source_address, 0x0000_0414);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .dma_controller
                .write_source_address(register_bank, GbaDmaChannelId::Dma0, waitcnt_dma_source_address)?;
            machine
                .dma_controller
                .write_destination_address(register_bank, GbaDmaChannelId::Dma0, waitcnt_address)?;
            machine
                .dma_controller
                .write_transfer_unit_count(register_bank, GbaDmaChannelId::Dma0, 1)?;
            machine
                .dma_controller
                .write_control(register_bank, GbaDmaChannelId::Dma0, 0x8000)
        })
        .unwrap();

    let dma_service_summary = machine
        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary_and_diagnostics(false)
        .unwrap();

    assert_eq!(dma_service_summary.serviced_transfer_count(), 1);
    assert_eq!(dma_service_summary.diagnostics().transfer_count(), 0);
}

#[test]
fn waitcnt_dma_writes_keep_instruction_audio_mmio_replay_timing_available() {
    let mut machine = build_sound1_restart_halfword_store_test_machine();
    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let instruction_cycle_count = instruction_step.cycle_count();
    let waitcnt_dma_source_address = 0x0200_1C10;
    let waitcnt_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET);

    write_word(&mut machine, waitcnt_dma_source_address, 0x0000_0414);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .dma_controller
                .write_source_address(register_bank, GbaDmaChannelId::Dma0, waitcnt_dma_source_address)?;
            machine
                .dma_controller
                .write_destination_address(register_bank, GbaDmaChannelId::Dma0, waitcnt_address)?;
            machine
                .dma_controller
                .write_transfer_unit_count(register_bank, GbaDmaChannelId::Dma0, 1)?;
            machine
                .dma_controller
                .write_control(register_bank, GbaDmaChannelId::Dma0, 0x8000)
        })
        .unwrap();

    let dma_service_summary = machine
        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary()
        .unwrap();
    let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
    let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
    let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();

    assert_eq!(dma_service_summary, GbaMachineDmaServiceSummary::new(1, true));
    let dma_service_diagnostics = dma_service_summary.diagnostics();
    assert_eq!(dma_service_diagnostics.transfer_count(), 1);
    assert_eq!(dma_service_diagnostics.completed_channel_transfer_count(), 1);
    assert_eq!(dma_service_diagnostics.audio_mmio_replay_unsafe_transfer_count(), 0);
    assert_eq!(
        dma_service_diagnostics.trigger_counts()[crate::GbaMachineDmaServiceTrigger::PostInstruction.index()],
        1
    );
    assert_eq!(
        dma_service_diagnostics.transfer_timing_counts()[emulation_gba_dma::GbaDmaTransferTiming::Immediate.index()],
        1
    );
    assert_eq!(dma_service_diagnostics.channel_counts()[GbaDmaChannelId::Dma0.index()], 1);
    assert_eq!(
        dma_service_diagnostics.transfer_width_counts()[emulation_gba_dma::GbaDmaTransferWidth::Halfword.index()],
        1
    );

    service_instruction_runtime_boundaries(
        &mut machine,
        &mut machine_step_outcome,
        &mut arm7tdmi_step_summary,
        &mut runtime_boundary_accumulator,
        &instruction_step,
        None,
        None,
        instruction_cycle_count,
        Some(dma_service_summary),
        crate::GbaMachineStepCollection::Full,
        None,
    )
    .unwrap();

    assert_eq!(runtime_boundary_accumulator.recorded_active_cycle_count, instruction_cycle_count);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET))?, 0x0414);
            assert_eq!(
                machine
                    .audio_controller
                    .current_mixed_stereo_sample(register_bank)?,
                GbaAudioStereoSample::default(),
            );
            Ok(())
        })
        .unwrap();
}

#[test]
fn machine_step_advances_cartridge_rtc_from_elapsed_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);

    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.step(GBA_RTC_SECOND_CYCLE_COUNT).unwrap();

    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert_eq!(cartridge_hardware_state.rtc_time_bytes(), Some([0x00, 0x01, 0x01, 0x06, 0x00, 0x00, 0x01]));
}

#[test]
fn eventless_runtime_advance_steps_when_below_all_boundaries() {
    let mut machine = GbaMachine::new().unwrap();
    let starting_ppu_phase_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();

    assert!(try_advance_runtime_eventlessly(&mut machine, 1).unwrap());
    assert_eq!(machine.ppu_controller.cycles_until_next_phase_edge(), starting_ppu_phase_cycle_count - 1,);
}

#[test]
fn eventless_runtime_advance_rejects_exact_audio_boundary() {
    let mut machine = GbaMachine::new().unwrap();
    let exact_audio_boundary_cycle_count = machine.audio_controller.cycles_until_next_eventless_boundary();
    let starting_ppu_phase_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();

    assert!(!try_advance_runtime_eventlessly(&mut machine, exact_audio_boundary_cycle_count).unwrap());
    assert_eq!(machine.ppu_controller.cycles_until_next_phase_edge(), starting_ppu_phase_cycle_count,);
}

#[test]
fn eventless_runtime_advance_cycle_count_stops_before_the_earliest_boundary() {
    let mut machine = GbaMachine::new().unwrap();
    let next_boundary = next_eventless_runtime_boundary(&mut machine).unwrap().unwrap();

    assert_eq!(
        resolve_eventless_runtime_advance_cycle_count(&mut machine, next_boundary.cycle_count + 16).unwrap(),
        if next_boundary.cycle_count <= 1 {
            None
        } else {
            Some(next_boundary.cycle_count - 1)
        },
    );
}

#[test]
fn fresh_eventful_runtime_boundary_does_not_record_live_reconciliation() {
    let mut machine = GbaMachine::new().unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let next_boundary = next_eventless_runtime_boundary(&mut machine).unwrap();

    assert!(next_boundary.is_some());
    assert_eq!(
        machine
            .arm7tdmi_performance_counters()
            .runtime_boundary_live_reconcile_count(),
        0
    );
}

#[test]
fn eventless_runtime_advance_cycle_count_uses_positive_cached_boundary() {
    let mut machine = GbaMachine::new().unwrap();
    let ppu_source_bitmask = GbaMachineRuntimeDeadlineSource::Ppu.bitmask();
    machine.set_cached_eventful_runtime_boundary(Some((9, ppu_source_bitmask)));

    assert_eq!(resolve_eventless_runtime_advance_cycle_count(&mut machine, 20).unwrap(), Some(8));
    assert_eq!(
        machine.cached_eventful_runtime_boundary(),
        GbaMachineRuntimeDeadlineBoundaryCacheEntry::Boundary {
            cycle_count: 9,
            source_bitmask: ppu_source_bitmask
        }
    );
}

#[test]
fn eventless_runtime_advance_cycle_count_clamps_stale_cached_boundary_to_ppu_phase_edge() {
    let mut machine = GbaMachine::new().unwrap();
    let ppu_source_bitmask = GbaMachineRuntimeDeadlineSource::Ppu.bitmask();
    let ppu_advance_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge() - 5;
    machine
        .ppu_controller
        .advance_cycles_without_phase_edge(ppu_advance_cycle_count)
        .unwrap();
    machine.set_cached_eventful_runtime_boundary(Some((20, ppu_source_bitmask)));

    assert_eq!(resolve_eventless_runtime_advance_cycle_count(&mut machine, 20).unwrap(), Some(4));
}

#[test]
fn next_eventless_runtime_boundary_clamps_stale_cached_boundary_to_live_ppu_phase_edge() {
    let mut machine = GbaMachine::new().unwrap();
    let ppu_source_bitmask = GbaMachineRuntimeDeadlineSource::Ppu.bitmask();
    let ppu_advance_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge() - 6;
    machine
        .ppu_controller
        .advance_cycles_without_phase_edge(ppu_advance_cycle_count)
        .unwrap();
    machine.set_cached_eventful_runtime_boundary(Some((20, ppu_source_bitmask)));

    let next_boundary = next_eventless_runtime_boundary(&mut machine).unwrap().unwrap();

    assert_eq!(next_boundary.cycle_count, 6);
    assert!(
        next_boundary
            .reasons
            .contains(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge)
    );
    assert_eq!(
        machine.cached_eventful_runtime_boundary(),
        GbaMachineRuntimeDeadlineBoundaryCacheEntry::Boundary {
            cycle_count: 6,
            source_bitmask: ppu_source_bitmask
        }
    );
}

#[test]
fn stale_cached_eventful_runtime_boundary_records_live_reconciliation_source() {
    let mut machine = GbaMachine::new().unwrap();
    let ppu_source_bitmask = GbaMachineRuntimeDeadlineSource::Ppu.bitmask();
    let ppu_advance_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge() - 6;
    machine
        .ppu_controller
        .advance_cycles_without_phase_edge(ppu_advance_cycle_count)
        .unwrap();
    machine.set_cached_eventful_runtime_boundary(Some((20, ppu_source_bitmask)));
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let next_boundary = next_eventless_runtime_boundary(&mut machine).unwrap().unwrap();
    let performance_counters = machine.arm7tdmi_performance_counters();

    assert_eq!(next_boundary.cycle_count, 6);
    assert_eq!(performance_counters.runtime_boundary_live_reconcile_count(), 1);
    assert_eq!(
        performance_counters.runtime_boundary_live_reconcile_source_counts()[GbaMachineArm7tdmiRuntimeBoundaryLiveReconcileSource::Ppu.index()],
        1
    );
}

#[test]
fn eventless_runtime_advance_cycle_count_clamps_stale_cached_boundary_to_timer_overflow() {
    let mut machine = GbaMachine::new().unwrap();
    let ppu_source_bitmask = GbaMachineRuntimeDeadlineSource::Ppu.bitmask();
    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFE);
    machine
        .timer_controller
        .write_control(machine.memory_map.io_register_bank_mut().unwrap(), GbaTimerId::Timer0, 0x0080)
        .unwrap();
    machine.set_cached_eventful_runtime_boundary(Some((20, ppu_source_bitmask)));

    assert_eq!(resolve_eventless_runtime_advance_cycle_count(&mut machine, 20).unwrap(), Some(1));
}

#[test]
fn eventless_runtime_advance_cycle_count_publishes_due_cached_boundary() {
    let mut machine = GbaMachine::new().unwrap();
    let timer_source_bitmask = GbaMachineRuntimeDeadlineSource::Timer.bitmask();
    machine.set_cached_eventful_runtime_boundary(Some((0, timer_source_bitmask)));

    assert_eq!(resolve_eventless_runtime_advance_cycle_count(&mut machine, 20).unwrap(), None);
    assert_eq!(
        machine.cached_eventful_runtime_boundary(),
        GbaMachineRuntimeDeadlineBoundaryCacheEntry::Boundary {
            cycle_count: 0,
            source_bitmask: timer_source_bitmask
        }
    );
    assert_eq!(
        machine.cached_non_low_power_scheduler_runtime_boundary(),
        GbaMachineRuntimeDeadlineBoundaryCacheEntry::Boundary {
            cycle_count: 0,
            source_bitmask: timer_source_bitmask
        }
    );
}

#[test]
fn exact_boundary_service_handles_live_timer_overflow_even_when_cached_reasons_omit_timer() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFF);
    machine
        .timer_controller
        .write_control(machine.memory_map.io_register_bank_mut().unwrap(), GbaTimerId::Timer0, 0x0080)
        .unwrap();
    let mut boundary_reasons = GbaMachineRuntimeBoundaryReasonSet::default();
    boundary_reasons.insert(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge);

    let exact_step = service_exact_runtime_boundary_cycle(&mut machine, boundary_reasons, 0, false).unwrap();

    assert_eq!(exact_step.timer_step_chunk.overflow_count(GbaTimerId::Timer0), 1);
}

#[test]
fn exact_boundary_service_handles_live_ppu_edge_even_when_cached_reasons_omit_ppu() {
    let mut machine = GbaMachine::new().unwrap();
    let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
    machine
        .ppu_controller
        .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count - 1)
        .unwrap();
    let mut boundary_reasons = GbaMachineRuntimeBoundaryReasonSet::default();
    boundary_reasons.insert(GbaMachineRuntimeBoundaryReason::AudioSample);

    service_exact_runtime_boundary_cycle(&mut machine, boundary_reasons, 0, false).unwrap();
}

#[test]
fn proven_quiet_window_rechecks_live_timer_boundary_before_eventless_advance() {
    let mut machine = GbaMachine::new().unwrap();
    let mut stale_quiet_window = GbaMachineLocalQuietWindowProof::capped_by_request(10);
    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFE);
    machine
        .timer_controller
        .write_control(machine.memory_map.io_register_bank_mut().unwrap(), GbaTimerId::Timer0, 0x0080)
        .unwrap();
    let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
    let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
    let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();

    service_runtime_step_cycles_with_proven_quiet_window(
        &mut machine,
        &mut machine_step_outcome,
        &mut arm7tdmi_step_summary,
        &mut runtime_boundary_accumulator,
        2,
        crate::GbaMachineStepCollection::Full,
        Some(&mut stale_quiet_window),
    )
    .unwrap();

    assert_eq!(machine.timer_controller.cycles_until_next_eventless_boundary(), Some(2));
    assert_eq!(stale_quiet_window, GbaMachineLocalQuietWindowProof::default());
}

#[test]
fn proven_eventless_quiet_window_rebases_to_live_safe_prefix_before_generic_remainder() {
    let mut machine = GbaMachine::new().unwrap();
    let mut stale_quiet_window = GbaMachineLocalQuietWindowProof::capped_by_request(10);
    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFE);
    machine
        .timer_controller
        .write_control(machine.memory_map.io_register_bank_mut().unwrap(), GbaTimerId::Timer0, 0x0080)
        .unwrap();
    let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
    let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
    let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();

    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();
    service_runtime_step_cycles_with_proven_quiet_window(
        &mut machine,
        &mut machine_step_outcome,
        &mut arm7tdmi_step_summary,
        &mut runtime_boundary_accumulator,
        2,
        crate::GbaMachineStepCollection::Full,
        Some(&mut stale_quiet_window),
    )
    .unwrap();

    let performance_counters = machine.arm7tdmi_performance_counters();
    assert_eq!(performance_counters.generic_runtime_flush_count(), 1);
    assert_eq!(performance_counters.generic_runtime_flush_after_rejected_proof_count(), 0);
    assert_eq!(performance_counters.generic_runtime_flush_without_proof_count(), 1);
    assert_eq!(
        performance_counters.generic_runtime_flush_after_rejected_proof_reason_counts()
            [GbaMachineArm7tdmiRejectedProofRuntimeFlushReason::EventlessLiveMismatch.index()],
        0
    );
    assert_eq!(machine.timer_controller.cycles_until_next_eventless_boundary(), Some(2));
    assert_eq!(stale_quiet_window, GbaMachineLocalQuietWindowProof::default());
}

#[test]
fn rejected_eventless_quiet_window_with_due_live_boundary_drains_without_requery() {
    let mut machine = GbaMachine::new().unwrap();
    let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
    machine
        .ppu_controller
        .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count)
        .unwrap();
    let mut stale_quiet_window = GbaMachineLocalQuietWindowProof::capped_by_request(10);
    let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
    let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
    let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();

    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();
    service_runtime_step_cycles_with_proven_quiet_window(
        &mut machine,
        &mut machine_step_outcome,
        &mut arm7tdmi_step_summary,
        &mut runtime_boundary_accumulator,
        1,
        crate::GbaMachineStepCollection::Full,
        Some(&mut stale_quiet_window),
    )
    .unwrap();

    let performance_counters = machine.arm7tdmi_performance_counters();
    assert_eq!(performance_counters.runtime_quiet_window_query_count(), 0);
    assert_eq!(performance_counters.generic_runtime_flush_count(), 1);
    assert_eq!(performance_counters.generic_runtime_flush_after_rejected_proof_count(), 1);
    assert_eq!(
        performance_counters.generic_runtime_flush_after_rejected_proof_reason_counts()
            [GbaMachineArm7tdmiRejectedProofRuntimeFlushReason::EventlessLiveMismatch.index()],
        1
    );
    assert_eq!(performance_counters.exact_runtime_boundary_cycle_count(), 1);
    assert_eq!(stale_quiet_window, GbaMachineLocalQuietWindowProof::default());
}

#[test]
fn exact_eventless_runtime_boundary_uses_cached_boundary_state() {
    let mut machine = GbaMachine::new().unwrap();
    let ppu_source_bitmask = GbaMachineRuntimeDeadlineSource::Ppu.bitmask();

    machine.set_cached_eventful_runtime_boundary(Some((0, ppu_source_bitmask)));
    assert!(exact_eventless_runtime_boundary_is_due(&mut machine).unwrap());
    assert_eq!(
        machine.cached_eventful_runtime_boundary(),
        GbaMachineRuntimeDeadlineBoundaryCacheEntry::Boundary {
            cycle_count: 0,
            source_bitmask: ppu_source_bitmask
        }
    );
    assert_eq!(
        machine.cached_non_low_power_scheduler_runtime_boundary(),
        GbaMachineRuntimeDeadlineBoundaryCacheEntry::Boundary {
            cycle_count: 0,
            source_bitmask: ppu_source_bitmask
        }
    );

    machine.set_cached_eventful_runtime_boundary(Some((7, ppu_source_bitmask)));
    assert!(!exact_eventless_runtime_boundary_is_due(&mut machine).unwrap());
    assert_eq!(
        machine.cached_eventful_runtime_boundary(),
        GbaMachineRuntimeDeadlineBoundaryCacheEntry::Boundary {
            cycle_count: 7,
            source_bitmask: ppu_source_bitmask
        }
    );

    machine.set_cached_eventful_runtime_boundary(None);
    assert!(!exact_eventless_runtime_boundary_is_due(&mut machine).unwrap());
    assert_eq!(
        machine.cached_eventful_runtime_boundary(),
        GbaMachineRuntimeDeadlineBoundaryCacheEntry::NoBoundary
    );
}

#[test]
fn exact_eventless_runtime_boundary_publishes_live_due_ppu_when_cached_boundary_is_positive() {
    let mut machine = GbaMachine::new().unwrap();
    let ppu_source_bitmask = GbaMachineRuntimeDeadlineSource::Ppu.bitmask();
    let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
    machine
        .ppu_controller
        .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count)
        .unwrap();
    machine.set_cached_eventful_runtime_boundary(Some((7, ppu_source_bitmask)));

    assert!(exact_eventless_runtime_boundary_is_due(&mut machine).unwrap());
    assert_eq!(
        machine.cached_eventful_runtime_boundary(),
        GbaMachineRuntimeDeadlineBoundaryCacheEntry::Boundary {
            cycle_count: 0,
            source_bitmask: ppu_source_bitmask
        }
    );
    assert_eq!(
        machine.cached_non_low_power_scheduler_runtime_boundary(),
        GbaMachineRuntimeDeadlineBoundaryCacheEntry::Boundary {
            cycle_count: 0,
            source_bitmask: ppu_source_bitmask
        }
    );
}

#[test]
fn runtime_hardware_chunk_preserves_unserviced_deadline_cache_entries() {
    let mut machine = GbaMachine::new().unwrap();
    let audio_boundary_cycle_count = machine.audio_controller.cycles_until_next_eventless_boundary();
    let ppu_boundary_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
    assert!(audio_boundary_cycle_count < ppu_boundary_cycle_count);

    machine
        .refreshed_runtime_deadline_cycle_count(GbaMachineRuntimeDeadlineSource::Ppu)
        .unwrap();
    machine
        .refreshed_runtime_deadline_cycle_count(GbaMachineRuntimeDeadlineSource::Audio)
        .unwrap();
    machine
        .refreshed_runtime_deadline_cycle_count(GbaMachineRuntimeDeadlineSource::Timer)
        .unwrap();

    let runtime_hardware_step = step_runtime_hardware_chunk(&mut machine, audio_boundary_cycle_count).unwrap();

    assert!(!runtime_hardware_step.audio_step_chunk.is_eventless());
    assert!(runtime_hardware_step.ppu_runtime_step_outcome.is_eventless());
    assert_eq!(
        machine
            .cached_runtime_deadline_cycle_count(GbaMachineRuntimeDeadlineSource::Ppu)
            .unwrap(),
        Some(ppu_boundary_cycle_count - audio_boundary_cycle_count),
    );
}

#[test]
fn runtime_boundary_service_preserves_active_cycle_accounting_at_exact_boundaries() {
    let mut machine = GbaMachine::new().unwrap();
    let next_boundary = next_eventless_runtime_boundary(&mut machine).unwrap().unwrap();
    let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
    let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
    let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();
    arm7tdmi_step_summary.machine_active_cycle_count = next_boundary.cycle_count;

    service_runtime_step_cycles(
        &mut machine,
        &mut machine_step_outcome,
        &mut arm7tdmi_step_summary,
        &mut runtime_boundary_accumulator,
        next_boundary.cycle_count,
        crate::GbaMachineStepCollection::Full,
    )
    .unwrap();

    assert_eq!(runtime_boundary_accumulator.recorded_active_cycle_count, next_boundary.cycle_count);
    runtime_boundary_accumulator
        .finalize(&mut arm7tdmi_step_summary, &mut machine_step_outcome)
        .unwrap();
}

#[test]
fn runtime_boundary_diagnostics_record_eventless_advances_only_for_full_collection() {
    let mut full_machine = GbaMachine::new().unwrap();
    let mut runtime_essentials_machine = GbaMachine::new().unwrap();
    let mut full_outcome = crate::GbaMachineStepOutcome::default();
    let mut runtime_essentials_outcome = crate::GbaMachineStepOutcome::default();
    let mut full_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
    let mut runtime_essentials_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
    let mut full_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();
    let mut runtime_essentials_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();
    full_step_summary.machine_active_cycle_count = 1;
    runtime_essentials_step_summary.machine_active_cycle_count = 1;

    service_runtime_step_cycles(
        &mut full_machine,
        &mut full_outcome,
        &mut full_step_summary,
        &mut full_boundary_accumulator,
        1,
        crate::GbaMachineStepCollection::Full,
    )
    .unwrap();
    service_runtime_step_cycles(
        &mut runtime_essentials_machine,
        &mut runtime_essentials_outcome,
        &mut runtime_essentials_step_summary,
        &mut runtime_essentials_boundary_accumulator,
        1,
        crate::GbaMachineStepCollection::RuntimeEssentials,
    )
    .unwrap();

    assert_eq!(
        full_outcome
            .runtime_boundary_diagnostics()
            .eventless_advance_count(),
        1
    );
    assert_eq!(
        runtime_essentials_outcome
            .runtime_boundary_diagnostics()
            .eventless_advance_count(),
        0
    );
}

#[test]
fn runtime_service_matches_randomized_local_window_splits() {
    const TOTAL_RUNTIME_CYCLE_COUNT: u32 = 5_000;

    let whole_window_run = service_runtime_cycle_windows_for_test(&[TOTAL_RUNTIME_CYCLE_COUNT]);
    let split_window_run = service_runtime_cycle_windows_for_test(&deterministic_runtime_window_sequence(TOTAL_RUNTIME_CYCLE_COUNT));

    assert_eq!(split_window_run.step_summary, whole_window_run.step_summary);
    assert_eq!(
        split_window_run
            .machine
            .ppu_controller
            .cycles_until_next_phase_edge(),
        whole_window_run
            .machine
            .ppu_controller
            .cycles_until_next_phase_edge()
    );
    assert_eq!(
        split_window_run
            .machine
            .audio_controller
            .cycles_until_next_eventless_boundary(),
        whole_window_run
            .machine
            .audio_controller
            .cycles_until_next_eventless_boundary()
    );
    assert_eq!(
        split_window_run
            .machine
            .timer_controller
            .cycles_until_next_eventless_boundary(),
        whole_window_run
            .machine
            .timer_controller
            .cycles_until_next_eventless_boundary()
    );
}

#[test]
fn runtime_boundary_diagnostics_record_exact_boundary_reasons() {
    let mut machine = GbaMachine::new().unwrap();
    let next_boundary = next_eventless_runtime_boundary(&mut machine).unwrap().unwrap();
    let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
    let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
    let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();
    arm7tdmi_step_summary.machine_active_cycle_count = next_boundary.cycle_count;

    service_runtime_step_cycles(
        &mut machine,
        &mut machine_step_outcome,
        &mut arm7tdmi_step_summary,
        &mut runtime_boundary_accumulator,
        next_boundary.cycle_count,
        crate::GbaMachineStepCollection::Full,
    )
    .unwrap();

    let diagnostics = machine_step_outcome.runtime_boundary_diagnostics();
    assert_eq!(diagnostics.exact_boundary_cycle_count(), 1);
    assert_eq!(diagnostics.hardware_chunk_count(), 0);
    assert_eq!(diagnostics.eventless_advance_count(), 1);
    for boundary_reason in [
        GbaMachineRuntimeBoundaryReason::PpuPhaseEdge,
        GbaMachineRuntimeBoundaryReason::AudioSample,
        GbaMachineRuntimeBoundaryReason::TimerOverflow,
        GbaMachineRuntimeBoundaryReason::SerialTransfer,
        GbaMachineRuntimeBoundaryReason::IrqEntryDeadline,
        GbaMachineRuntimeBoundaryReason::LowPowerWake,
        GbaMachineRuntimeBoundaryReason::AudioMmioReplayWrite,
    ] {
        let diagnostic_reason = boundary_reason.diagnostic_reason();
        assert_eq!(
            diagnostics.reason_counts()[diagnostic_reason.index()] != 0,
            next_boundary.reasons.contains(boundary_reason),
            "unexpected diagnostic count for {}",
            diagnostic_reason.label(),
        );
    }
}

#[test]
fn proven_quiet_window_services_exact_eventful_boundary_without_requery() {
    let mut machine = GbaMachine::new().unwrap();
    let next_boundary = next_eventless_runtime_boundary(&mut machine).unwrap().unwrap();
    let mut proven_quiet_window = machine_local_runtime_quiet_window(&mut machine, next_boundary.cycle_count).unwrap();
    let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
    let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
    let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();
    arm7tdmi_step_summary.machine_active_cycle_count = next_boundary.cycle_count;

    assert_eq!(machine.arm7tdmi_runtime_safe_active_block_proven_exact_boundary_flush_count(), 0);
    service_runtime_step_cycles_with_proven_quiet_window(
        &mut machine,
        &mut machine_step_outcome,
        &mut arm7tdmi_step_summary,
        &mut runtime_boundary_accumulator,
        next_boundary.cycle_count,
        crate::GbaMachineStepCollection::Full,
        Some(&mut proven_quiet_window),
    )
    .unwrap();

    assert_eq!(machine.arm7tdmi_runtime_safe_active_block_proven_exact_boundary_flush_count(), 1);
    assert_eq!(proven_quiet_window.cycle_count(), 0);
    assert_eq!(runtime_boundary_accumulator.recorded_active_cycle_count, next_boundary.cycle_count);
    let diagnostics = machine_step_outcome.runtime_boundary_diagnostics();
    assert_eq!(diagnostics.exact_boundary_cycle_count(), 1);
    assert_eq!(diagnostics.eventless_advance_count(), 1);
    runtime_boundary_accumulator
        .finalize(&mut arm7tdmi_step_summary, &mut machine_step_outcome)
        .unwrap();
}

#[test]
fn proven_quiet_window_services_inner_eventful_boundary_without_requery_when_remainder_is_live_quiet() {
    let mut machine = GbaMachine::new().unwrap();
    let next_boundary = next_eventless_runtime_boundary(&mut machine).unwrap().unwrap();
    let mut proven_quiet_window = machine_local_runtime_quiet_window(&mut machine, next_boundary.cycle_count).unwrap();
    let active_cycle_count = next_boundary.cycle_count + 2;
    let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
    let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
    let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();
    arm7tdmi_step_summary.machine_active_cycle_count = active_cycle_count;

    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();
    service_runtime_step_cycles_with_proven_quiet_window(
        &mut machine,
        &mut machine_step_outcome,
        &mut arm7tdmi_step_summary,
        &mut runtime_boundary_accumulator,
        active_cycle_count,
        crate::GbaMachineStepCollection::Full,
        Some(&mut proven_quiet_window),
    )
    .unwrap();

    let performance_counters = machine.arm7tdmi_performance_counters();
    assert_eq!(performance_counters.runtime_quiet_window_query_count(), 0);
    assert_eq!(performance_counters.generic_runtime_flush_count(), 0);
    assert_eq!(performance_counters.proven_exact_boundary_runtime_flush_count(), 1);
    assert_eq!(proven_quiet_window.cycle_count(), 0);
    assert_eq!(runtime_boundary_accumulator.recorded_active_cycle_count, active_cycle_count);
    let diagnostics = machine_step_outcome.runtime_boundary_diagnostics();
    assert_eq!(diagnostics.exact_boundary_cycle_count(), 1);
    assert_eq!(diagnostics.eventless_advance_count(), 2);
}

#[test]
fn proven_quiet_window_services_irq_entry_deadline_without_requery() {
    let mut machine = GbaMachine::new().unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);
    let mut proven_quiet_window = machine_local_runtime_quiet_window(&mut machine, 3).unwrap();
    let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
    let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
    let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();

    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();
    consume_machine_active_cycles(&mut machine, &mut arm7tdmi_step_summary, 3).unwrap();
    service_runtime_step_cycles_with_proven_quiet_window(
        &mut machine,
        &mut machine_step_outcome,
        &mut arm7tdmi_step_summary,
        &mut runtime_boundary_accumulator,
        3,
        crate::GbaMachineStepCollection::Full,
        Some(&mut proven_quiet_window),
    )
    .unwrap();

    let performance_counters = machine.arm7tdmi_performance_counters();
    assert_eq!(performance_counters.runtime_quiet_window_query_count(), 0);
    assert_eq!(performance_counters.generic_runtime_flush_count(), 0);
    assert_eq!(performance_counters.proven_eventless_runtime_flush_count(), 1);
    assert_eq!(proven_quiet_window.cycle_count(), 0);
    assert_eq!(runtime_boundary_accumulator.recorded_active_cycle_count, 3);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(0));
}

#[test]
fn proven_quiet_window_keeps_low_power_wake_on_generic_path() {
    let mut machine = GbaMachine::new().unwrap();
    let mut proven_quiet_window =
        GbaMachineLocalQuietWindowProof::stopped_by_boundary(GbaMachineRuntimeBoundary::new(3, GbaMachineRuntimeBoundaryReason::LowPowerWake));
    let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
    let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
    let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();

    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();
    service_runtime_step_cycles_with_proven_quiet_window(
        &mut machine,
        &mut machine_step_outcome,
        &mut arm7tdmi_step_summary,
        &mut runtime_boundary_accumulator,
        3,
        crate::GbaMachineStepCollection::Full,
        Some(&mut proven_quiet_window),
    )
    .unwrap();

    let performance_counters = machine.arm7tdmi_performance_counters();
    assert_eq!(performance_counters.proven_eventless_runtime_flush_count(), 0);
    assert_eq!(performance_counters.generic_runtime_flush_count(), 1);
    assert_eq!(performance_counters.runtime_quiet_window_query_count(), 1);
}

#[test]
fn proven_exact_eventful_quiet_window_rechecks_live_timer_boundary_before_prefix() {
    let mut machine = GbaMachine::new().unwrap();
    let mut proven_quiet_window =
        GbaMachineLocalQuietWindowProof::stopped_by_boundary(GbaMachineRuntimeBoundary::new(3, GbaMachineRuntimeBoundaryReason::PpuPhaseEdge));
    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFE);
    machine
        .timer_controller
        .write_control(machine.memory_map.io_register_bank_mut().unwrap(), GbaTimerId::Timer0, 0x0080)
        .unwrap();
    let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
    let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
    let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();

    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();
    service_runtime_step_cycles_with_proven_quiet_window(
        &mut machine,
        &mut machine_step_outcome,
        &mut arm7tdmi_step_summary,
        &mut runtime_boundary_accumulator,
        3,
        crate::GbaMachineStepCollection::Full,
        Some(&mut proven_quiet_window),
    )
    .unwrap();

    let performance_counters = machine.arm7tdmi_performance_counters();
    assert_eq!(performance_counters.proven_exact_boundary_runtime_flush_count(), 0);
    assert_eq!(performance_counters.generic_runtime_flush_count(), 1);
    assert_eq!(performance_counters.runtime_quiet_window_query_count(), 0);
    assert_eq!(
        performance_counters.generic_runtime_flush_after_rejected_proof_reason_counts()
            [GbaMachineArm7tdmiRejectedProofRuntimeFlushReason::ExactBoundaryPrefixMismatch.index()],
        1
    );
    assert!(
        machine_step_outcome
            .runtime_boundary_diagnostics()
            .failed_eventless_advance_count()
            != 0
    );
}

#[test]
fn proven_inner_eventful_quiet_window_drains_live_prefix_mismatch_without_requery() {
    let mut machine = GbaMachine::new().unwrap();
    let mut proven_quiet_window =
        GbaMachineLocalQuietWindowProof::stopped_by_boundary(GbaMachineRuntimeBoundary::new(3, GbaMachineRuntimeBoundaryReason::PpuPhaseEdge));
    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer0, 0xFFFE);
    machine
        .timer_controller
        .write_control(machine.memory_map.io_register_bank_mut().unwrap(), GbaTimerId::Timer0, 0x0080)
        .unwrap();
    let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
    let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
    let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();

    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();
    service_runtime_step_cycles_with_proven_quiet_window(
        &mut machine,
        &mut machine_step_outcome,
        &mut arm7tdmi_step_summary,
        &mut runtime_boundary_accumulator,
        4,
        crate::GbaMachineStepCollection::Full,
        Some(&mut proven_quiet_window),
    )
    .unwrap();

    let performance_counters = machine.arm7tdmi_performance_counters();
    assert_eq!(performance_counters.proven_exact_boundary_runtime_flush_count(), 0);
    assert_eq!(performance_counters.generic_runtime_flush_count(), 1);
    assert_eq!(performance_counters.runtime_quiet_window_query_count(), 0);
    assert_eq!(
        performance_counters.generic_runtime_flush_after_rejected_proof_reason_counts()
            [GbaMachineArm7tdmiRejectedProofRuntimeFlushReason::InnerBoundaryPrefixMismatch.index()],
        1
    );
    assert!(
        machine_step_outcome
            .runtime_boundary_diagnostics()
            .failed_eventless_advance_count()
            != 0
    );
}

struct RuntimeCycleWindowRun {
    machine: GbaMachine,
    step_summary: super::GbaMachineArm7tdmiStepSummary,
}

fn service_runtime_cycle_windows_for_test(runtime_cycle_windows: &[u32]) -> RuntimeCycleWindowRun {
    let total_runtime_cycle_count = runtime_cycle_windows.iter().copied().sum();
    let mut machine = GbaMachine::new().unwrap();
    let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
    let mut step_summary = super::GbaMachineArm7tdmiStepSummary {
        machine_active_cycle_count: total_runtime_cycle_count,
        ..Default::default()
    };
    let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();

    for &runtime_cycle_window in runtime_cycle_windows {
        service_runtime_step_cycles(
            &mut machine,
            &mut machine_step_outcome,
            &mut step_summary,
            &mut runtime_boundary_accumulator,
            runtime_cycle_window,
            crate::GbaMachineStepCollection::RuntimeEssentials,
        )
        .unwrap();
    }

    runtime_boundary_accumulator
        .finalize(&mut step_summary, &mut machine_step_outcome)
        .unwrap();

    RuntimeCycleWindowRun { machine, step_summary }
}

fn deterministic_runtime_window_sequence(total_runtime_cycle_count: u32) -> Vec<u32> {
    let mut remaining_cycle_count = total_runtime_cycle_count;
    let mut runtime_cycle_windows = Vec::new();
    let mut random_state = 0xC0DE_5197u32;

    while remaining_cycle_count != 0 {
        random_state = random_state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let max_window_cycle_count = remaining_cycle_count.min(197);
        let runtime_cycle_window = (random_state % max_window_cycle_count).saturating_add(1);
        runtime_cycle_windows.push(runtime_cycle_window);
        remaining_cycle_count -= runtime_cycle_window;
    }

    runtime_cycle_windows
}

const fn test_instruction_step(cycle_count: u32) -> GbaMachineArm7tdmiInstructionStep {
    GbaMachineArm7tdmiInstructionStep::new(
        cycle_count,
        ArmExecutionMode::Arm,
        0x0800_0000,
        0,
        GbaMachineArm7tdmiInstructionExecutionOutcome::WiiUVirtualConsoleNoOp,
        None,
    )
}

#[test]
fn one_cycle_runtime_boundaries_use_exact_service_instead_of_broad_hardware_chunks() {
    let mut machine = GbaMachine::new().unwrap();
    let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
    assert!(ppu_phase_edge_cycle_count > 1);
    machine
        .ppu_controller
        .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count - 1)
        .unwrap();

    let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
    let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
    let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();
    arm7tdmi_step_summary.machine_active_cycle_count = 1;

    service_runtime_step_cycles(
        &mut machine,
        &mut machine_step_outcome,
        &mut arm7tdmi_step_summary,
        &mut runtime_boundary_accumulator,
        1,
        crate::GbaMachineStepCollection::Full,
    )
    .unwrap();

    let diagnostics = machine_step_outcome.runtime_boundary_diagnostics();
    assert_eq!(runtime_boundary_accumulator.recorded_active_cycle_count, 1);
    assert_eq!(diagnostics.exact_boundary_cycle_count(), 1);
    assert_eq!(diagnostics.hardware_chunk_count(), 0);
    assert_eq!(diagnostics.reason_counts()[GbaMachineRuntimeBoundaryDiagnosticReason::PpuPhaseEdge.index()], 1);
    assert_eq!(
        arm7tdmi_step_summary
            .ppu_runtime_step_outcome
            .ppu_step_outcome
            .hblank_start_count(),
        1
    );
}

#[test]
fn due_now_runtime_boundaries_use_exact_service_instead_of_broad_hardware_chunks() {
    let mut machine = GbaMachine::new().unwrap();
    machine.set_cached_eventful_runtime_boundary(Some((0, GbaMachineRuntimeDeadlineSource::Ppu.bitmask())));
    let mut machine_step_outcome = crate::GbaMachineStepOutcome::default();
    let mut arm7tdmi_step_summary = super::GbaMachineArm7tdmiStepSummary::default();
    let mut runtime_boundary_accumulator = GbaMachineRuntimeBoundaryAccumulator::default();
    arm7tdmi_step_summary.machine_active_cycle_count = 1;

    service_runtime_step_cycles(
        &mut machine,
        &mut machine_step_outcome,
        &mut arm7tdmi_step_summary,
        &mut runtime_boundary_accumulator,
        1,
        crate::GbaMachineStepCollection::Full,
    )
    .unwrap();

    let diagnostics = machine_step_outcome.runtime_boundary_diagnostics();
    assert_eq!(runtime_boundary_accumulator.recorded_active_cycle_count, 1);
    assert_eq!(diagnostics.exact_boundary_cycle_count(), 1);
    assert_eq!(diagnostics.hardware_chunk_count(), 0);
    assert_eq!(diagnostics.reason_counts()[GbaMachineRuntimeBoundaryDiagnosticReason::PpuPhaseEdge.index()], 1);
}

#[test]
fn exact_service_matches_broad_hardware_chunk_for_simultaneous_ppu_timer_boundary() {
    let mut exact_machine = build_timer0_overflow_irq_test_machine();
    let mut broad_machine = build_timer0_overflow_irq_test_machine();
    let ppu_phase_edge_cycle_count = exact_machine.ppu_controller.cycles_until_next_phase_edge();
    assert!(ppu_phase_edge_cycle_count > 1);
    exact_machine
        .ppu_controller
        .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count - 1)
        .unwrap();
    broad_machine
        .ppu_controller
        .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count - 1)
        .unwrap();

    let next_boundary = next_eventless_runtime_boundary(&mut exact_machine)
        .unwrap()
        .unwrap();
    assert_eq!(next_boundary.cycle_count, 1);
    assert!(
        next_boundary
            .reasons
            .contains(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge)
    );
    assert!(
        next_boundary
            .reasons
            .contains(GbaMachineRuntimeBoundaryReason::TimerOverflow)
    );
    let exact_step = service_exact_runtime_boundary_cycle(&mut exact_machine, next_boundary.reasons, 0, false).unwrap();
    let broad_step = step_runtime_hardware_chunk(&mut broad_machine, 1).unwrap();

    let mut exact_step_without_dma_accounting = exact_step;
    exact_step_without_dma_accounting.ppu_dma_boundary_summary = super::GbaMachinePpuDmaBoundarySummary::default();
    exact_step_without_dma_accounting.timer_overflow_irq_delay_handled_counts_at_exact_boundary = [0; super::GBA_TIMER_COUNT];
    assert_eq!(exact_step_without_dma_accounting, broad_step);
    assert_eq!(exact_step.ppu_dma_boundary_summary.hblank_trigger_count, 1);
    assert_eq!(read_timer0_count(&exact_machine), read_timer0_count(&broad_machine));
    assert_eq!(
        exact_machine.ppu_controller.cycles_until_next_phase_edge(),
        broad_machine.ppu_controller.cycles_until_next_phase_edge()
    );
    assert_eq!(
        exact_machine
            .memory_map
            .io_register_bank()
            .unwrap()
            .interrupt_request(),
        broad_machine
            .memory_map
            .io_register_bank()
            .unwrap()
            .interrupt_request(),
    );
}

#[test]
fn exact_service_eventlessly_advances_active_serial_transfer_during_due_ppu_boundary_cycle() {
    let mut exact_machine = GbaMachine::new().unwrap();
    let mut broad_machine = GbaMachine::new().unwrap();
    exact_machine.write_serial_mode_control(0x0000).unwrap();
    broad_machine.write_serial_mode_control(0x0000).unwrap();
    exact_machine.activate_secondary_normal_transfer(64).unwrap();
    broad_machine.activate_secondary_normal_transfer(64).unwrap();
    let ppu_phase_edge_cycle_count = exact_machine.ppu_controller.cycles_until_next_phase_edge();
    assert!(ppu_phase_edge_cycle_count > 1);
    exact_machine
        .ppu_controller
        .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count)
        .unwrap();
    broad_machine
        .ppu_controller
        .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count)
        .unwrap();

    let next_boundary = next_eventless_runtime_boundary(&mut exact_machine)
        .unwrap()
        .unwrap();
    assert_eq!(next_boundary.cycle_count, 0);
    assert!(
        next_boundary
            .reasons
            .contains(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge)
    );
    assert!(
        !next_boundary
            .reasons
            .contains(GbaMachineRuntimeBoundaryReason::SerialTransfer)
    );
    let exact_step = service_exact_runtime_boundary_cycle(&mut exact_machine, next_boundary.reasons, 0, false).unwrap();
    let broad_step = step_runtime_hardware_chunk(&mut broad_machine, 1).unwrap();

    assert_eq!(exact_step.active_cycle_count, broad_step.active_cycle_count);
    assert_eq!(exact_step.timer_step_chunk, broad_step.timer_step_chunk);
    assert_eq!(exact_step.audio_step_chunk, broad_step.audio_step_chunk);
    assert_eq!(exact_step.ppu_runtime_step_outcome, broad_step.ppu_runtime_step_outcome);
    assert_eq!(exact_step.serial_step_outcome, GbaSerialStepOutcome::default());
    assert_eq!(exact_step.ppu_dma_boundary_summary.hblank_trigger_count, 1);
    assert_eq!(
        exact_machine.active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0,
            remaining_cycle_count: 63,
            total_cycle_count: 64,
        })
    );
    assert_eq!(exact_machine.active_serial_transfer().unwrap(), broad_machine.active_serial_transfer().unwrap());
}

#[test]
fn due_ppu_boundary_services_hblank_dma_before_public_step_fallback() {
    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, 0x0200_0200, 0x1111);
    write_halfword(&mut machine, 0x0200_0202, 0x2222);
    configure_dma_registers(&mut machine, GbaDmaChannelId::Dma1, 0x0200_0200, 0x0300_0200, 1, 0xA200);
    let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
    machine
        .ppu_controller
        .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count)
        .unwrap();

    let mut step_outcome = crate::GbaMachineStepOutcome::default();
    machine
        .step_into_with_collection(1, &mut step_outcome, crate::GbaMachineStepCollection::Full)
        .unwrap();

    assert_eq!(step_outcome.ppu_step_outcome().hblank_start_count(), 1);
    assert_eq!(step_outcome.hblank_dma_activation_count(), 1);
    assert_eq!(step_outcome.serviced_dma_transfer_count(), 1);
    assert_eq!(read_halfword(&machine, 0x0300_0200), 0x1111);
    assert_eq!(read_halfword(&machine, 0x0300_0202), 0);
}

#[test]
fn exact_timer_boundary_consumes_timer_irq_delay_with_remaining_cycles() {
    let mut machine = build_timer0_overflow_irq_test_machine();
    let next_boundary = next_eventless_runtime_boundary(&mut machine).unwrap().unwrap();

    assert_eq!(next_boundary.cycle_count, 1);
    assert!(
        next_boundary
            .reasons
            .contains(GbaMachineRuntimeBoundaryReason::TimerOverflow)
    );

    let exact_step = service_exact_runtime_boundary_cycle(&mut machine, next_boundary.reasons, 3, false).unwrap();

    assert_eq!(exact_step.timer_step_chunk.overflow_count(GbaTimerId::Timer0), 1);
    assert_eq!(
        exact_step.timer_overflow_irq_delay_handled_counts_at_exact_boundary[GbaTimerId::Timer0.index()],
        1
    );
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(4));
}

#[test]
fn runtime_essentials_keeps_timer_irq_timing_without_public_timer_chunks() {
    let mut full_machine = build_timer0_overflow_irq_test_machine();
    let mut runtime_essentials_machine = build_timer0_overflow_irq_test_machine();
    let mut full_outcome = crate::GbaMachineStepOutcome::default();
    let mut runtime_essentials_outcome = crate::GbaMachineStepOutcome::default();

    full_machine
        .step_into_with_collection(1, &mut full_outcome, crate::GbaMachineStepCollection::Full)
        .unwrap();
    runtime_essentials_machine
        .step_into_with_collection(1, &mut runtime_essentials_outcome, crate::GbaMachineStepCollection::RuntimeEssentials)
        .unwrap();

    assert_eq!(
        full_outcome
            .timer_step_outcome()
            .overflow_count(GbaTimerId::Timer0),
        1
    );
    assert_eq!(
        runtime_essentials_outcome
            .timer_step_outcome()
            .overflow_count(GbaTimerId::Timer0),
        0
    );
    assert_eq!(read_timer0_count(&runtime_essentials_machine), read_timer0_count(&full_machine));
    assert_eq!(
        runtime_essentials_machine
            .memory_map
            .io_register_bank()
            .unwrap()
            .interrupt_request(),
        full_machine
            .memory_map
            .io_register_bank()
            .unwrap()
            .interrupt_request()
    );
    assert_eq!(
        runtime_essentials_machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        full_machine.arm7tdmi_irq_entry_delay_remaining_cycles
    );
}

#[test]
fn eventless_runtime_boundary_reports_the_earliest_default_boundary() {
    let mut machine = GbaMachine::new().unwrap();
    let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
    let audio_boundary_cycle_count = machine.audio_controller.cycles_until_next_eventless_boundary();
    let next_boundary = next_eventless_runtime_boundary(&mut machine).unwrap().unwrap();

    assert_eq!(next_boundary.cycle_count, ppu_phase_edge_cycle_count.min(audio_boundary_cycle_count));
    assert_eq!(
        next_boundary
            .reasons
            .contains(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge),
        ppu_phase_edge_cycle_count == next_boundary.cycle_count,
    );
    assert_eq!(
        next_boundary
            .reasons
            .contains(GbaMachineRuntimeBoundaryReason::AudioSample),
        audio_boundary_cycle_count == next_boundary.cycle_count,
    );
}

#[test]
fn local_quiet_window_reports_request_cap_without_a_near_boundary() {
    let mut machine = GbaMachine::new().unwrap();

    let quiet_window = machine_local_runtime_quiet_window(&mut machine, 10).unwrap();

    assert_eq!(quiet_window.cycle_count(), 10);
    assert_eq!(quiet_window.stopping_reasons(), None);
    assert_eq!(
        super::prepared_static_runtime_window_lease_stop_kind(quiet_window),
        GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind::RequestCap
    );
}

#[test]
fn local_quiet_window_reports_the_boundary_that_stops_the_proof() {
    let mut machine = GbaMachine::new().unwrap();
    let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
    assert!(ppu_phase_edge_cycle_count > 1);
    machine
        .ppu_controller
        .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count - 1)
        .unwrap();

    let quiet_window = machine_local_runtime_quiet_window(&mut machine, 10).unwrap();
    let stopping_reasons = quiet_window
        .stopping_reasons()
        .expect("expected the quiet-window proof to stop at a PPU boundary");

    assert_eq!(quiet_window.cycle_count(), 1);
    assert!(stopping_reasons.contains(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge));
}

#[test]
fn local_quiet_window_eventless_prefix_stops_before_eventful_boundary() {
    let mut machine = GbaMachine::new().unwrap();
    let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
    assert!(ppu_phase_edge_cycle_count > 4);
    machine
        .ppu_controller
        .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count - 4)
        .unwrap();

    let quiet_window = machine_local_runtime_quiet_window(&mut machine, 10).unwrap();

    assert_eq!(quiet_window.cycle_count(), 4);
    assert_eq!(quiet_window.eventless_prefix_before_eventful_boundary(), Some(3));
    assert_eq!(
        super::prepared_static_runtime_window_lease_stop_kind(quiet_window),
        GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind::HardwareObservableBoundary
    );
}

#[test]
fn local_quiet_window_clamps_stale_cached_scheduler_boundary_to_live_ppu_phase_edge() {
    let mut machine = GbaMachine::new().unwrap();
    let ppu_source_bitmask = GbaMachineRuntimeDeadlineSource::Ppu.bitmask();
    let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
    assert!(ppu_phase_edge_cycle_count > 6);
    machine
        .ppu_controller
        .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count - 6)
        .unwrap();
    machine.set_cached_non_low_power_scheduler_runtime_boundary(Some((14, ppu_source_bitmask)));

    let quiet_window = machine_local_runtime_quiet_window(&mut machine, 14).unwrap();
    let stopping_reasons = quiet_window
        .stopping_reasons()
        .expect("expected stale scheduler cache to be clamped by the live PPU edge");

    assert_eq!(quiet_window.cycle_count(), 6);
    assert!(stopping_reasons.contains(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge));
    assert_eq!(
        machine.cached_non_low_power_scheduler_runtime_boundary(),
        GbaMachineRuntimeDeadlineBoundaryCacheEntry::Boundary {
            cycle_count: 6,
            source_bitmask: ppu_source_bitmask
        }
    );
}

#[test]
fn local_quiet_window_eventless_prefix_rejects_scheduler_only_boundary() {
    let mut machine = GbaMachine::new().unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    let quiet_window = machine_local_runtime_quiet_window(&mut machine, 10).unwrap();

    assert_eq!(quiet_window.cycle_count(), 3);
    assert_eq!(quiet_window.eventless_prefix_before_eventful_boundary(), None);
    assert_eq!(
        super::prepared_static_runtime_window_lease_stop_kind(quiet_window),
        GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind::SchedulerDeadline
    );
}

#[test]
fn exact_eventless_runtime_guard_publishes_due_boundary_cache() {
    let mut machine = GbaMachine::new().unwrap();
    let ppu_phase_edge_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
    machine
        .ppu_controller
        .advance_cycles_without_phase_edge(ppu_phase_edge_cycle_count)
        .unwrap();

    assert!(exact_eventless_runtime_boundary_is_due(&mut machine).unwrap());
    assert_eq!(
        machine.cached_eventful_runtime_boundary(),
        GbaMachineRuntimeDeadlineBoundaryCacheEntry::Boundary {
            cycle_count: 0,
            source_bitmask: GbaMachineRuntimeDeadlineSource::Ppu.bitmask()
        }
    );
    assert_eq!(
        machine.cached_non_low_power_scheduler_runtime_boundary(),
        GbaMachineRuntimeDeadlineBoundaryCacheEntry::Boundary {
            cycle_count: 0,
            source_bitmask: GbaMachineRuntimeDeadlineSource::Ppu.bitmask()
        }
    );

    let next_boundary = next_eventless_runtime_boundary(&mut machine).unwrap().unwrap();
    assert_eq!(next_boundary.cycle_count, 0);
    assert!(
        next_boundary
            .reasons
            .contains(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge)
    );
}

#[test]
fn scheduler_runtime_boundary_surfaces_exact_irq_deadlines() {
    let mut machine = GbaMachine::new().unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(0);

    let next_boundary = next_scheduler_runtime_boundary(&mut machine).unwrap().unwrap();

    assert_eq!(next_boundary.cycle_count, 0);
    assert!(
        next_boundary
            .reasons
            .contains(GbaMachineRuntimeBoundaryReason::IrqEntryDeadline)
    );
}

#[test]
fn scheduler_runtime_boundary_surfaces_positive_irq_deadlines() {
    let mut machine = GbaMachine::new().unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(1);

    let next_boundary = next_scheduler_runtime_boundary(&mut machine).unwrap().unwrap();

    assert_eq!(next_boundary.cycle_count, 1);
    assert!(
        next_boundary
            .reasons
            .contains(GbaMachineRuntimeBoundaryReason::IrqEntryDeadline)
    );
}

#[test]
fn low_power_wake_runtime_boundary_is_unarmed_without_a_pending_wake_source() {
    let mut machine = GbaMachine::new().unwrap();
    machine.arm7tdmi_low_power_state = Some(GbaMachineArm7tdmiLowPowerState::Halt);

    assert_eq!(low_power_wake_cycles_until_next_runtime_boundary(&mut machine).unwrap(), None);
}

#[test]
fn scheduler_runtime_boundary_surfaces_low_power_wake_edges() {
    let mut machine = GbaMachine::new().unwrap();
    machine.arm7tdmi_low_power_state = Some(GbaMachineArm7tdmiLowPowerState::Halt);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::VBlank.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            request_interrupt(register_bank, GbaInterruptKind::VBlank);
            Ok(())
        })
        .unwrap();

    let next_boundary = next_scheduler_runtime_boundary(&mut machine).unwrap().unwrap();

    assert_eq!(next_boundary.cycle_count, 0);
    assert!(
        next_boundary
            .reasons
            .contains(GbaMachineRuntimeBoundaryReason::LowPowerWake)
    );
}

#[test]
fn runtime_boundary_candidate_merges_equal_cycle_reasons() {
    let mut next_boundary = Some(GbaMachineRuntimeBoundary::new(4, GbaMachineRuntimeBoundaryReason::PpuPhaseEdge));

    record_runtime_boundary_candidate(
        &mut next_boundary,
        runtime_boundary_candidate(Some(4), GbaMachineRuntimeBoundaryReason::AudioSample),
    );

    let next_boundary = next_boundary.unwrap();
    assert_eq!(next_boundary.cycle_count, 4);
    assert!(
        next_boundary
            .reasons
            .contains(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge)
    );
    assert!(
        next_boundary
            .reasons
            .contains(GbaMachineRuntimeBoundaryReason::AudioSample)
    );
}

fn build_sound1_restart_halfword_store_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_1C00;
    let sound1_restart_control_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND1CNT_X_OFFSET);
    let sound1_restart_control_value = 0x87FF;

    write_word(&mut machine, instruction_address, AUDIO_CONTROL_HALFWORD_STORE_OPCODE);
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0080,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x1070,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0001,
            )?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0xF0C0,
            )
        })
        .unwrap();
    initialize_arm7tdmi_instruction_execution(&mut machine, instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, sound1_restart_control_address)?;
            register_file.write_register(1, sound1_restart_control_value)
        })
        .unwrap();

    machine
}

fn build_timer0_overflow_irq_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_TM0CNT_LO_OFFSET),
                Arm7tdmiMemoryAccessWidth::Word,
                0x00C0_FFFF,
            )
        })
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)
        })
        .unwrap();

    machine
}

fn read_timer0_count(machine: &GbaMachine) -> u16 {
    machine
        .memory_map
        .io_register_bank()
        .unwrap()
        .read_halfword(u32::from(GBA_IO_REGISTER_TM0CNT_LO_OFFSET))
        .unwrap()
}

fn configure_dma_registers(
    machine: &mut GbaMachine,
    channel_id: GbaDmaChannelId,
    source_address: u32,
    destination_address: u32,
    transfer_unit_count: u16,
    control_value: u16,
) {
    let source_register_address = GBA_IO_START_ADDRESS + u32::from(channel_id.source_register_offsets().0);
    let destination_register_address = GBA_IO_START_ADDRESS + u32::from(channel_id.destination_register_offsets().0);
    let count_and_control_register_address = GBA_IO_START_ADDRESS + u32::from(channel_id.transfer_unit_count_register_offset());
    let count_and_control_value = u32::from(transfer_unit_count) | (u32::from(control_value) << 16);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(source_register_address, Arm7tdmiMemoryAccessWidth::Word, source_address)?;
            memory.store(destination_register_address, Arm7tdmiMemoryAccessWidth::Word, destination_address)?;
            memory.store(count_and_control_register_address, Arm7tdmiMemoryAccessWidth::Word, count_and_control_value)
        })
        .unwrap();
}

fn initialize_arm7tdmi_instruction_execution(
    machine: &mut GbaMachine,
    instruction_address: u32,
) {
    machine.arm7tdmi_execution_enabled = true;
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8))
        .unwrap();
}

fn initialize_thumb_arm7tdmi_instruction_execution(
    machine: &mut GbaMachine,
    instruction_address: u32,
) {
    machine.arm7tdmi_execution_enabled = true;
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();
}

fn assert_prepared_direct_memory_thumb_io_halfword_load_executes(
    local_address: u16,
    expected_value: u16,
    initialize_io: impl FnOnce(&mut GbaMachine),
) {
    const ENTRY_ADDRESS: u32 = 0x0800_0000;
    let load_address = GBA_IO_START_ADDRESS + u32::from(local_address);
    let mut rom_bytes = build_test_rtc_cartridge_rom(0x0002_0000);
    rom_bytes[0..2].copy_from_slice(&0x8810u16.to_le_bytes());
    rom_bytes[2..4].copy_from_slice(&0xE7FEu16.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.set_execution_diagnostics_enabled(false);
    initialize_io(&mut machine);
    machine.import_static_arm7tdmi_prepared_block_memory_entries(&[
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_read(2, 0, 2, 0),
        ),
    ]);
    initialize_thumb_arm7tdmi_instruction_execution(&mut machine, ENTRY_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(2, load_address))
        .unwrap();
    machine.set_arm7tdmi_performance_counters_enabled(true);
    machine.reset_arm7tdmi_performance_counters();

    let prepared_run_step = execute_prepared_static_span_run_for_current_execution(&mut machine, 64)
        .unwrap()
        .expect("expected prepared IO halfword load to execute");

    assert_eq!(prepared_run_step.executed_instruction_count(), 1);
    assert!(!prepared_run_step.requires_runtime_flush_after_read());
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), u32::from(expected_value));
    let counters = machine.arm7tdmi_performance_counters();
    assert_eq!(counters.prepared_effect_block_entry_execution_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_execution_instruction_count(), 1);
    assert_eq!(counters.prepared_effect_block_entry_fallback_count(), 0);
    assert_eq!(
        counters.prepared_direct_memory_runtime_guard_reason_counts()
            [GbaMachineArm7tdmiPreparedDirectMemoryRuntimeGuardReason::LoadSurfaceRuntimeEventful.index()],
        0
    );
}

fn read_halfword(
    machine: &GbaMachine,
    address: u32,
) -> u16 {
    let byte_0 = machine.memory_map.read_u8(address).unwrap();
    let byte_1 = machine.memory_map.read_u8(address + 1).unwrap();
    u16::from_le_bytes([byte_0, byte_1])
}

fn read_word(
    machine: &GbaMachine,
    address: u32,
) -> u32 {
    let byte_0 = machine.memory_map.read_u8(address).unwrap();
    let byte_1 = machine.memory_map.read_u8(address + 1).unwrap();
    let byte_2 = machine.memory_map.read_u8(address + 2).unwrap();
    let byte_3 = machine.memory_map.read_u8(address + 3).unwrap();
    u32::from_le_bytes([byte_0, byte_1, byte_2, byte_3])
}

fn write_halfword(
    machine: &mut GbaMachine,
    address: u32,
    value: u16,
) {
    let [byte_0, byte_1] = value.to_le_bytes();
    machine.memory_map.write_u8(address, byte_0).unwrap();
    machine.memory_map.write_u8(address + 1, byte_1).unwrap();
}

fn write_word(
    machine: &mut GbaMachine,
    address: u32,
    value: u32,
) {
    let [byte_0, byte_1, byte_2, byte_3] = value.to_le_bytes();
    machine.memory_map.write_u8(address, byte_0).unwrap();
    machine.memory_map.write_u8(address + 1, byte_1).unwrap();
    machine.memory_map.write_u8(address + 2, byte_2).unwrap();
    machine.memory_map.write_u8(address + 3, byte_3).unwrap();
}

fn build_test_thumb_bulk_fill_plan(entry_address: u32) -> EffectGraphBulkMemoryPlan {
    build_test_thumb_bulk_fill_plan_with_destination_start_offset(entry_address, 0)
}

fn build_test_thumb_bulk_fill_plan_with_destination_start_offset(
    entry_address: u32,
    destination_start_offset: u32,
) -> EffectGraphBulkMemoryPlan {
    let bytes = [0u8; 4];
    let snapshot = emulation_common_effect_graph_representations::EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
        EffectGraphNormalizedRegion::new(u64::from(entry_address), bytes.len() as u64),
        &bytes,
        EffectGraphExecutableRegionMutability::Immutable,
        0,
    )]);
    let report = build_effect_graph_audit(vec![
        build_test_thumb_memory_write(entry_address, Some(entry_address + 2), 2, 1, 4, destination_start_offset),
        build_test_thumb_memory_write(entry_address + 2, None, 2, 1, 4, destination_start_offset.saturating_add(4)),
    ]);
    let bundle = build_effect_graph_summary_bundle_from_blocks(&snapshot, &report, EffectInstructionSet::ARM7TDMI_THUMB, 1);
    let contracts = EffectGraphDenseMemoryExecutorContracts::from_bundle(&bundle);
    let plans = EffectGraphBulkMemoryPlans::from_bundle_and_contracts(&bundle, &contracts);
    let effect_block_handle = bundle.executable_spans()[0]
        .executable_effect_block_handle()
        .expect("fill effect block");

    *plans.plan(plans.plan_handle_for_effect_block(effect_block_handle))
}

fn build_test_thumb_bulk_copy_plan(entry_address: u32) -> EffectGraphBulkMemoryPlan {
    build_test_thumb_bulk_copy_plan_with_offsets(entry_address, 0, 0)
}

fn build_test_thumb_bulk_copy_plan_with_offsets(
    entry_address: u32,
    source_start_offset: u32,
    destination_start_offset: u32,
) -> EffectGraphBulkMemoryPlan {
    let bytes = [0u8; 4];
    let snapshot = emulation_common_effect_graph_representations::EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
        EffectGraphNormalizedRegion::new(u64::from(entry_address), bytes.len() as u64),
        &bytes,
        EffectGraphExecutableRegionMutability::Immutable,
        0,
    )]);
    let report = build_effect_graph_audit(vec![
        build_test_thumb_memory_read(entry_address, Some(entry_address + 2), 2, 1, 4, source_start_offset),
        build_test_thumb_memory_write(entry_address + 2, None, 3, 1, 4, destination_start_offset),
    ]);
    let bundle = build_effect_graph_summary_bundle_from_blocks(&snapshot, &report, EffectInstructionSet::ARM7TDMI_THUMB, 1);
    let contracts = EffectGraphDenseMemoryExecutorContracts::from_bundle(&bundle);
    let plans = EffectGraphBulkMemoryPlans::from_bundle_and_contracts(&bundle, &contracts);
    let effect_block_handle = bundle.executable_spans()[0]
        .executable_effect_block_handle()
        .expect("copy effect block");

    *plans.plan(plans.plan_handle_for_effect_block(effect_block_handle))
}

fn build_test_arm_bulk_fill_plan(entry_address: u32) -> EffectGraphBulkMemoryPlan {
    let bytes = [0u8; 8];
    let snapshot = emulation_common_effect_graph_representations::EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
        EffectGraphNormalizedRegion::new(u64::from(entry_address), bytes.len() as u64),
        &bytes,
        EffectGraphExecutableRegionMutability::Immutable,
        0,
    )]);
    let report = build_effect_graph_audit(vec![
        build_test_arm_memory_write(entry_address, Some(entry_address + 4), 2, 1, 4, 0),
        build_test_arm_memory_write(entry_address + 4, None, 2, 1, 4, 4),
    ]);
    let bundle = build_effect_graph_summary_bundle_from_blocks(&snapshot, &report, EffectInstructionSet::ARM7TDMI_ARM, 1);
    let contracts = EffectGraphDenseMemoryExecutorContracts::from_bundle(&bundle);
    let plans = EffectGraphBulkMemoryPlans::from_bundle_and_contracts(&bundle, &contracts);
    let effect_block_handle = bundle.executable_spans()[0]
        .executable_effect_block_handle()
        .expect("ARM fill effect block");

    *plans.plan(plans.plan_handle_for_effect_block(effect_block_handle))
}

fn build_test_arm_bulk_copy_plan(entry_address: u32) -> EffectGraphBulkMemoryPlan {
    let bytes = [0u8; 8];
    let snapshot = emulation_common_effect_graph_representations::EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
        EffectGraphNormalizedRegion::new(u64::from(entry_address), bytes.len() as u64),
        &bytes,
        EffectGraphExecutableRegionMutability::Immutable,
        0,
    )]);
    let report = build_effect_graph_audit(vec![
        build_test_arm_memory_read(entry_address, Some(entry_address + 4), 2, 1, 4, 0),
        build_test_arm_memory_write(entry_address + 4, None, 3, 1, 4, 0),
    ]);
    let bundle = build_effect_graph_summary_bundle_from_blocks(&snapshot, &report, EffectInstructionSet::ARM7TDMI_ARM, 1);
    let contracts = EffectGraphDenseMemoryExecutorContracts::from_bundle(&bundle);
    let plans = EffectGraphBulkMemoryPlans::from_bundle_and_contracts(&bundle, &contracts);
    let effect_block_handle = bundle.executable_spans()[0]
        .executable_effect_block_handle()
        .expect("ARM copy effect block");

    *plans.plan(plans.plan_handle_for_effect_block(effect_block_handle))
}

fn build_test_arm_memory_read(
    address: u32,
    next_address: Option<u32>,
    base_register_index: u8,
    data_register_index: u8,
    access_byte_width: u8,
    immediate_offset: u32,
) -> EffectGraphInstructionFacts {
    EffectGraphInstructionFacts::new_with_memory_effect_operand_and_edges(
        u64::from(address),
        4,
        EffectInstructionSet::ARM7TDMI_ARM,
        EffectGraphInstructionClass::MemoryRead,
        EffectGraphMemoryEffectKind::Read,
        EffectGraphMemoryOperandShape::with_immediate_offset(base_register_index, data_register_index, access_byte_width, immediate_offset),
        next_address.map(u64::from),
        EffectGraphInstructionEdges::empty(),
    )
}

fn build_test_arm_memory_write(
    address: u32,
    next_address: Option<u32>,
    base_register_index: u8,
    data_register_index: u8,
    access_byte_width: u8,
    immediate_offset: u32,
) -> EffectGraphInstructionFacts {
    EffectGraphInstructionFacts::new_with_memory_effect_operand_and_edges(
        u64::from(address),
        4,
        EffectInstructionSet::ARM7TDMI_ARM,
        EffectGraphInstructionClass::MemoryWrite,
        EffectGraphMemoryEffectKind::Write,
        EffectGraphMemoryOperandShape::with_immediate_offset(base_register_index, data_register_index, access_byte_width, immediate_offset),
        next_address.map(u64::from),
        EffectGraphInstructionEdges::empty(),
    )
}

fn build_test_thumb_memory_read(
    address: u32,
    next_address: Option<u32>,
    base_register_index: u8,
    data_register_index: u8,
    access_byte_width: u8,
    immediate_offset: u32,
) -> EffectGraphInstructionFacts {
    EffectGraphInstructionFacts::new_with_memory_effect_operand_and_edges(
        u64::from(address),
        2,
        EffectInstructionSet::ARM7TDMI_THUMB,
        EffectGraphInstructionClass::MemoryRead,
        EffectGraphMemoryEffectKind::Read,
        EffectGraphMemoryOperandShape::with_immediate_offset(base_register_index, data_register_index, access_byte_width, immediate_offset),
        next_address.map(u64::from),
        EffectGraphInstructionEdges::empty(),
    )
}

fn build_test_thumb_memory_write(
    address: u32,
    next_address: Option<u32>,
    base_register_index: u8,
    data_register_index: u8,
    access_byte_width: u8,
    immediate_offset: u32,
) -> EffectGraphInstructionFacts {
    EffectGraphInstructionFacts::new_with_memory_effect_operand_and_edges(
        u64::from(address),
        2,
        EffectInstructionSet::ARM7TDMI_THUMB,
        EffectGraphInstructionClass::MemoryWrite,
        EffectGraphMemoryEffectKind::Write,
        EffectGraphMemoryOperandShape::with_immediate_offset(base_register_index, data_register_index, access_byte_width, immediate_offset),
        next_address.map(u64::from),
        EffectGraphInstructionEdges::empty(),
    )
}

fn build_test_rtc_cartridge_rom(rom_byte_count: usize) -> Vec<u8> {
    let mut rom_bytes = vec![0xFF; rom_byte_count];

    rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_0000u32.to_le_bytes());
    rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
    rom_bytes[0x00AC..0x00B0].copy_from_slice(b"ABCE");
    rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
    rom_bytes[0x00B2] = 0x96;
    rom_bytes[0x00B3] = 0x00;
    rom_bytes[0x00B4] = 0x00;
    rom_bytes[0x00B5..0x00BC].copy_from_slice(&[0x00; 7]);
    rom_bytes[0x00BC] = 3;
    rom_bytes[0x00BD] = GbaCartridgeHeader::compute_checksum_from_rom_bytes(&rom_bytes).unwrap();
    rom_bytes[0x0100..0x0108].copy_from_slice(b"SIIRTC_V");

    rom_bytes
}
