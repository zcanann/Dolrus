use common_errors::DolrusError;
use common_types::ArenaHandle;
use emulation_arm_core::ArmExecutionMode;

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use super::arm7tdmi_effect_block::{
    GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute, GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload, GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute,
    GbaMachineArm7tdmiPreparedMemoryEntryKind, GbaMachineArm7tdmiPreparedRegisterEffectPayload, GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute,
};
use super::arm7tdmi_prepared_block_memory_backend::GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt;
use super::arm7tdmi_prepared_dense_memory_backend::GbaMachineArm7tdmiPreparedTableInitRunAttempt;
use super::arm7tdmi_prepared_register_backend::GbaMachineArm7tdmiPreparedRegisterRunAttempt;
use super::arm7tdmi_prepared_static_entry_contract::{GbaMachineArm7tdmiPreparedStaticEntryContract, GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract};
use super::arm7tdmi_timing::GbaMachineArm7tdmiFetchKind;
use crate::gba_machine_arm7tdmi_performance_counters::{
    GbaMachineArm7tdmiPreparedEffectBlockEntryClass, GbaMachineArm7tdmiPreparedEffectBlockFallbackReason, GbaMachineArm7tdmiPreparedRuntimeSuppressionSource,
};

fn prepared_memory_layout_is_copy_payload(memory_effect_layout: emulation_common_effect_graph_representations::EffectGraphMemoryEffectLayout) -> bool {
    !memory_effect_layout.is_block_effect()
        && memory_effect_layout.is_read_effect()
        && memory_effect_layout.is_write_effect()
        && memory_effect_layout.transfer_byte_count() >= 16
}

fn declined_prepared_memory_entry_fallback_reason(
    memory_entry_kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
    prepared_direct_memory_payload_op_count: u16,
) -> GbaMachineArm7tdmiPreparedEffectBlockFallbackReason {
    if memory_entry_kind == GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory && prepared_direct_memory_payload_op_count != 0 {
        return GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::RuntimeGuard;
    }
    if memory_entry_kind == GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory {
        return GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::PreparedBackendDeclined;
    }
    GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::UnsupportedInstruction
}

const fn runtime_suppression_source(
    reason: GbaMachineArm7tdmiPreparedEffectBlockFallbackReason,
    entry_class: GbaMachineArm7tdmiPreparedEffectBlockEntryClass,
) -> GbaMachineArm7tdmiPreparedRuntimeSuppressionSource {
    GbaMachineArm7tdmiPreparedRuntimeSuppressionSource::from_fallback(reason, entry_class)
}

impl GbaMachine {
    pub(super) fn execute_prepared_static_span_member_run_after_span_entry_guard(
        &mut self,
        run_contract: &GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        match run_contract.foreground_entry_route() {
            GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::RegisterOrSpan => self.execute_prepared_static_register_only_span_member_run(run_contract),
            GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::DirectMemoryEntry => self.execute_prepared_static_direct_memory_span_member_run(run_contract),
            GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::BlockMemoryEntry | GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::Span => {
                self.execute_prepared_static_block_memory_span_member_run(run_contract)
            }
            GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::ControlEntry => self.execute_prepared_static_control_span_member_run(run_contract),
            GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::None => self.execute_prepared_static_block_memory_span_member_run(run_contract),
        }
    }

    fn execute_prepared_static_control_span_member_run(
        &mut self,
        run_contract: &GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let prepared_run_step = self.execute_prepared_static_control_entry_run(*run_contract.entry_contract(), run_contract.exit_contract())?;
        validate_prepared_static_span_member_run_contract(self, run_contract, prepared_run_step)
    }

    pub(super) fn execute_prepared_static_control_entry_run(
        &mut self,
        entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        exit_contract: emulation_common_effect_graph_representations::EffectGraphPreparedExitContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let instruction_address = entry_contract.instruction_address();
        if entry_contract.max_cycle_count() == 0 || entry_contract.op_count() == 0 {
            let fallback_reason = GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::EmptyRun;
            let entry_class = GbaMachineArm7tdmiPreparedEffectBlockEntryClass::Unknown;
            self.record_prepared_static_entry_runtime_reject_until_suppressed_with_source_for_entry_contract(
                &entry_contract,
                runtime_suppression_source(fallback_reason, entry_class),
            );
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason_with_class(fallback_reason, entry_class, instruction_address);
            return Ok(None);
        }
        if entry_contract.op_count() != 1 || !exit_contract.has_dynamic_exit() {
            let fallback_reason = GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::UnsupportedInstruction;
            let entry_class = GbaMachineArm7tdmiPreparedEffectBlockEntryClass::Unknown;
            self.record_prepared_static_entry_runtime_reject_until_suppressed_with_source_for_entry_contract(
                &entry_contract,
                runtime_suppression_source(fallback_reason, entry_class),
            );
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason_with_class(fallback_reason, entry_class, instruction_address);
            return Ok(None);
        }
        if self.execution_diagnostics_enabled() {
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason_with_class(
                    GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::UnsupportedInstruction,
                    GbaMachineArm7tdmiPreparedEffectBlockEntryClass::Unknown,
                    instruction_address,
                );
            return Ok(None);
        }
        if !entry_contract.validate_current_execution(self)? {
            let fallback_reason = GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::RuntimeGuard;
            let entry_class = GbaMachineArm7tdmiPreparedEffectBlockEntryClass::Unknown;
            self.record_prepared_static_entry_runtime_reject_until_suppressed_with_source_for_entry_contract(
                &entry_contract,
                runtime_suppression_source(fallback_reason, entry_class),
            );
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason_with_class(fallback_reason, entry_class, instruction_address);
            return Ok(None);
        }

        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let terminal_fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let mut working_register_file = self.arm7tdmi_register_file.clone();
        let terminal_branch_exit = match entry_contract.execution_mode() {
            ArmExecutionMode::Arm => Self::try_execute_prepared_arm_terminal_branch_exit_at_op_index(
                entry_contract,
                exit_contract,
                0,
                terminal_fetch_kind,
                &mut working_register_file,
                self.arm7tdmi_game_pak_prefetch_state,
                timing_surface,
                0,
            )?,
            ArmExecutionMode::Thumb => Self::try_execute_prepared_thumb_terminal_branch_exit_at_op_index(
                entry_contract,
                exit_contract,
                0,
                terminal_fetch_kind,
                &mut working_register_file,
                self.arm7tdmi_game_pak_prefetch_state,
                timing_surface,
                0,
            )?,
        };
        let Some(terminal_branch_exit) = terminal_branch_exit else {
            let fallback_reason = GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::UnsupportedInstruction;
            let entry_class = GbaMachineArm7tdmiPreparedEffectBlockEntryClass::Unknown;
            self.record_prepared_static_entry_runtime_reject_until_suppressed_with_source_for_entry_contract(
                &entry_contract,
                runtime_suppression_source(fallback_reason, entry_class),
            );
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason_with_class(fallback_reason, entry_class, instruction_address);
            return Ok(None);
        };

        self.arm7tdmi_register_file = working_register_file;
        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        self.arm7tdmi_game_pak_prefetch_state = terminal_branch_exit.game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.apply_prepared_terminal_branch_queue_action(terminal_branch_exit.queue_action)?;
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution_with_class(1, GbaMachineArm7tdmiPreparedEffectBlockEntryClass::Unknown);

        Ok(Some(entry_contract.run_step(terminal_branch_exit.cycle_count, 1)))
    }

    fn execute_prepared_static_register_only_span_member_run(
        &mut self,
        run_contract: &GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let entry_contract = run_contract.entry_contract();
        let prepared_run_step = self.execute_prepared_static_register_only_entry_run(*entry_contract, run_contract.prepared_register_payload_handle())?;
        validate_prepared_static_span_member_run_contract(self, run_contract, prepared_run_step)
    }

    pub(super) fn execute_prepared_static_register_only_entry_run(
        &mut self,
        entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        prepared_register_payload_handle: ArenaHandle,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let instruction_address = entry_contract.instruction_address();
        let prepared_register_payload = self.prepared_register_effect_payload_for_payload_handle(prepared_register_payload_handle);
        if prepared_register_payload.op_count() != entry_contract.op_count() {
            let fallback_reason = GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::SourceMismatch;
            let entry_class = GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload;
            self.record_prepared_static_entry_runtime_reject_until_suppressed_with_source_for_entry_contract(
                &entry_contract,
                runtime_suppression_source(fallback_reason, entry_class),
            );
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason_with_class(fallback_reason, entry_class, instruction_address);
            return Ok(None);
        }
        self.execute_prepared_static_register_only_effect_block_entry_contract_run(entry_contract, prepared_register_payload)
    }

    fn execute_prepared_static_block_memory_span_member_run(
        &mut self,
        run_contract: &GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let entry_contract = run_contract.entry_contract();
        let instruction_address = entry_contract.instruction_address();
        let memory_entry_kind = run_contract.memory_entry_kind();
        if memory_entry_kind == GbaMachineArm7tdmiPreparedMemoryEntryKind::None {
            let fallback_reason = GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::SourceMismatch;
            let entry_class = run_contract.entry_class();
            self.record_prepared_static_entry_runtime_reject_until_suppressed_with_source_for_entry_contract(
                entry_contract,
                runtime_suppression_source(fallback_reason, entry_class),
            );
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason_with_class(fallback_reason, entry_class, instruction_address);
            return Ok(None);
        }
        if memory_entry_kind == GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory {
            return Err(DolrusError::new(
                "gba machine routed a prepared direct-memory entry through the block-memory span-member dispatcher",
            ));
        }
        let prepared_run_step = match memory_entry_kind {
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory => self.execute_prepared_static_block_memory_entry_run(
                *entry_contract,
                run_contract.memory_effect_layout(),
                run_contract.block_memory_backend_route(),
                run_contract.exit_contract(),
            )?,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory => self.execute_prepared_static_dense_memory_entry_run(
                *entry_contract,
                run_contract.memory_effect_layout(),
                run_contract.prepared_bulk_memory_plan_handle(),
            )?,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::None | GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory => None,
        };
        validate_prepared_static_span_member_run_contract(self, run_contract, prepared_run_step)
    }

    fn execute_prepared_static_direct_memory_span_member_run(
        &mut self,
        run_contract: &GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        self.execute_prepared_static_direct_memory_entry_run(
            *run_contract.entry_contract(),
            run_contract.memory_effect_layout(),
            run_contract.exit_contract(),
            run_contract.prepared_direct_memory_payload_handle(),
            run_contract.direct_memory_payload_route(),
            false,
        )
    }

    pub(super) fn execute_prepared_static_direct_memory_entry_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        memory_effect_layout: emulation_common_effect_graph_representations::EffectGraphMemoryEffectLayout,
        exit_contract: emulation_common_effect_graph_representations::EffectGraphPreparedExitContract,
        prepared_direct_memory_payload_handle: ArenaHandle,
        direct_memory_payload_route: GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute,
        supports_thumb_direct_memory_poll_loop: bool,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let prepared_direct_memory_payload = self.prepared_direct_memory_effect_payload_for_payload_handle(prepared_direct_memory_payload_handle);
        self.execute_prepared_static_direct_memory_entry_run_with_payload(
            run_contract,
            memory_effect_layout,
            exit_contract,
            prepared_direct_memory_payload,
            direct_memory_payload_route,
            supports_thumb_direct_memory_poll_loop,
        )
    }

    pub(super) fn execute_prepared_static_direct_memory_entry_run_with_payload(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        memory_effect_layout: emulation_common_effect_graph_representations::EffectGraphMemoryEffectLayout,
        exit_contract: emulation_common_effect_graph_representations::EffectGraphPreparedExitContract,
        prepared_direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
        direct_memory_payload_route: GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute,
        supports_thumb_direct_memory_poll_loop: bool,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let instruction_address = run_contract.instruction_address();
        let max_cycle_count = run_contract.max_cycle_count();
        let prepared_direct_memory_op_count = run_contract.op_count();
        let entry_class = GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory;
        if max_cycle_count == 0 || prepared_direct_memory_op_count == 0 {
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason_with_class(
                    GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::EmptyRun,
                    entry_class,
                    instruction_address,
                );
            return Ok(None);
        }
        if self.dma_controller.pending_channel().is_some() {
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason_with_class(
                    GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::PendingDma,
                    entry_class,
                    instruction_address,
                );
            return Ok(None);
        }

        if direct_memory_payload_route.allows_layout_entry_probe()
            && let Some(prepared_run_step) =
                self.try_execute_prepared_static_direct_memory_layout_effect_block_entry_run(run_contract, memory_effect_layout, exit_contract)?
        {
            return Ok(Some(prepared_run_step));
        }
        let prepared_direct_memory_payload_op_count = prepared_direct_memory_payload.op_count();
        if direct_memory_payload_route != GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute::None
            && prepared_direct_memory_payload_op_count != 0
            && let Some(prepared_run_step) = self.try_execute_prepared_static_composed_direct_memory_layout_effect_block_entry_run(
                run_contract,
                memory_effect_layout,
                prepared_direct_memory_payload,
                direct_memory_payload_route,
                exit_contract,
                supports_thumb_direct_memory_poll_loop,
            )?
        {
            return Ok(Some(prepared_run_step));
        }

        let fallback_reason =
            declined_prepared_memory_entry_fallback_reason(GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory, prepared_direct_memory_payload_op_count);
        self.record_prepared_static_entry_runtime_reject_until_suppressed_with_source_for_entry_contract(
            &run_contract,
            runtime_suppression_source(fallback_reason, entry_class),
        );
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_fallback_reason_with_class(fallback_reason, entry_class, instruction_address);
        Ok(None)
    }

    pub(super) fn execute_prepared_static_block_memory_entry_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        memory_effect_layout: emulation_common_effect_graph_representations::EffectGraphMemoryEffectLayout,
        block_memory_backend_route: GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute,
        exit_contract: emulation_common_effect_graph_representations::EffectGraphPreparedExitContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let instruction_address = run_contract.instruction_address();
        let max_cycle_count = run_contract.max_cycle_count();
        let prepared_block_memory_op_count = run_contract.op_count();
        let entry_class = GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory;
        if max_cycle_count == 0 || prepared_block_memory_op_count == 0 {
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason_with_class(
                    GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::EmptyRun,
                    entry_class,
                    instruction_address,
                );
            return Ok(None);
        }
        if self.dma_controller.pending_channel().is_some() {
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason_with_class(
                    GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::PendingDma,
                    entry_class,
                    instruction_address,
                );
            return Ok(None);
        }
        let backend_route = block_memory_backend_route;
        if matches!(
            backend_route,
            GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::ThumbSingleRegisterCopy | GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::ProbeOrder
        ) {
            match self.try_execute_prepared_static_thumb_single_register_block_copy_effect_block_entry_run(run_contract, memory_effect_layout, exit_contract)? {
                GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Executed(prepared_run_step) => return Ok(Some(prepared_run_step)),
                GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Rejected(reason) => {
                    self.arm7tdmi_performance_counters
                        .record_prepared_effect_block_entry_fallback_reason_with_class(reason, entry_class, instruction_address);
                    return Ok(None);
                }
                GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Declined => {}
            }
        }
        if matches!(
            backend_route,
            GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::ArmBlockTransfer | GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::ProbeOrder
        ) {
            if let Some(prepared_run_step) =
                self.try_execute_prepared_static_arm_block_transfer_layout_effect_block_entry_run(run_contract, memory_effect_layout)?
            {
                return Ok(Some(prepared_run_step));
            }
        }
        if matches!(
            backend_route,
            GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::ThumbStoreMultiple | GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::ProbeOrder
        ) {
            match self.try_execute_prepared_static_thumb_store_multiple_layout_effect_block_entry_run(run_contract, memory_effect_layout, exit_contract)? {
                GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Executed(prepared_run_step) => return Ok(Some(prepared_run_step)),
                GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Rejected(reason) => {
                    self.arm7tdmi_performance_counters
                        .record_prepared_effect_block_entry_fallback_reason_with_class(reason, entry_class, instruction_address);
                    return Ok(None);
                }
                GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Declined => {}
            }
        }
        if matches!(
            backend_route,
            GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::ThumbLoadMultiple | GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::ProbeOrder
        ) {
            match self.try_execute_prepared_static_thumb_load_multiple_layout_effect_block_entry_run(run_contract, memory_effect_layout, exit_contract)? {
                GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Executed(prepared_run_step) => return Ok(Some(prepared_run_step)),
                GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Rejected(reason) => {
                    self.arm7tdmi_performance_counters
                        .record_prepared_effect_block_entry_fallback_reason_with_class(reason, entry_class, instruction_address);
                    return Ok(None);
                }
                GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Declined => {}
            }
        }

        let fallback_reason = declined_prepared_memory_entry_fallback_reason(GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory, 0);
        if prepared_memory_layout_is_copy_payload(memory_effect_layout) {
            self.record_prepared_static_entry_runtime_reject_with_source_for_entry_contract(
                &run_contract,
                runtime_suppression_source(fallback_reason, entry_class),
            );
        } else {
            self.record_prepared_static_entry_runtime_reject_until_suppressed_with_source_for_entry_contract(
                &run_contract,
                runtime_suppression_source(fallback_reason, entry_class),
            );
        }
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_fallback_reason_with_class(fallback_reason, entry_class, instruction_address);
        Ok(None)
    }

    fn execute_prepared_static_dense_memory_entry_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        memory_effect_layout: emulation_common_effect_graph_representations::EffectGraphMemoryEffectLayout,
        prepared_bulk_memory_plan_handle: ArenaHandle,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let instruction_address = run_contract.instruction_address();
        let max_cycle_count = run_contract.max_cycle_count();
        let prepared_dense_memory_op_count = run_contract.op_count();
        let entry_class = GbaMachineArm7tdmiPreparedEffectBlockEntryClass::TableInit;
        if max_cycle_count == 0 || prepared_dense_memory_op_count == 0 {
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason_with_class(
                    GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::EmptyRun,
                    entry_class,
                    instruction_address,
                );
            return Ok(None);
        }
        if self.dma_controller.pending_channel().is_some() {
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason_with_class(
                    GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::PendingDma,
                    entry_class,
                    instruction_address,
                );
            return Ok(None);
        }

        match self.try_execute_prepared_static_table_init_effect_block_entry_run(run_contract, memory_effect_layout)? {
            GbaMachineArm7tdmiPreparedTableInitRunAttempt::Executed(prepared_run_step) => return Ok(Some(prepared_run_step)),
            GbaMachineArm7tdmiPreparedTableInitRunAttempt::Rejected(reason) => {
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_fallback_reason_with_class(reason, entry_class, instruction_address);
                return Ok(None);
            }
            GbaMachineArm7tdmiPreparedTableInitRunAttempt::Declined => {}
        }
        if let Some(prepared_run_step) =
            self.try_execute_prepared_static_bulk_memory_plan_handle_run_after_span_entry_guard(run_contract, prepared_bulk_memory_plan_handle)?
        {
            return Ok(Some(prepared_run_step));
        }

        let fallback_reason = declined_prepared_memory_entry_fallback_reason(GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory, 0);
        self.record_prepared_static_entry_runtime_reject_until_suppressed_with_source_for_entry_contract(
            &run_contract,
            runtime_suppression_source(fallback_reason, entry_class),
        );
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_fallback_reason_with_class(fallback_reason, entry_class, instruction_address);
        Ok(None)
    }

    fn execute_prepared_static_register_only_effect_block_entry_contract_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        prepared_register_payload: GbaMachineArm7tdmiPreparedRegisterEffectPayload,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let instruction_address = run_contract.instruction_address();
        let max_cycle_count = run_contract.max_cycle_count();
        let prepared_register_run_op_count = run_contract.op_count();
        if max_cycle_count == 0 || prepared_register_run_op_count == 0 {
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_with_class(GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload, instruction_address);
            return Ok(None);
        }

        match self.try_execute_prepared_static_register_payload_effect_block_entry_run(run_contract, prepared_register_payload)? {
            GbaMachineArm7tdmiPreparedRegisterRunAttempt::Executed(prepared_run_step) => return Ok(Some(prepared_run_step)),
            GbaMachineArm7tdmiPreparedRegisterRunAttempt::Rejected(reason) => {
                let entry_class = GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload;
                self.record_prepared_static_entry_runtime_reject_until_suppressed_with_source_for_entry_contract(
                    &run_contract,
                    runtime_suppression_source(reason, entry_class),
                );
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_fallback_reason_with_class(reason, entry_class, instruction_address);
                return Ok(None);
            }
            GbaMachineArm7tdmiPreparedRegisterRunAttempt::Declined => {}
        }

        let fallback_reason = GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::UnsupportedInstruction;
        let entry_class = GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload;
        self.record_prepared_static_entry_runtime_reject_until_suppressed_with_source_for_entry_contract(
            &run_contract,
            runtime_suppression_source(fallback_reason, entry_class),
        );
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_fallback_reason_with_class(fallback_reason, entry_class, instruction_address);
        Ok(None)
    }
}

fn validate_prepared_static_span_member_run_contract(
    machine: &GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract,
    prepared_run_step: Option<GbaMachineArm7tdmiActiveBlockTailRunStep>,
) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
    #[cfg(not(any(test, debug_assertions)))]
    {
        let _ = (machine, run_contract);
        return Ok(prepared_run_step);
    }

    #[cfg(any(test, debug_assertions))]
    validate_prepared_static_entry_image_run_contract(
        machine,
        run_contract.entry_contract(),
        run_contract.execution_image_entry(),
        run_contract.runtime_window_lease(),
        "prepared static span member",
        prepared_run_step,
    )
}

#[cfg(any(test, debug_assertions))]
fn validate_prepared_static_entry_image_run_contract(
    machine: &GbaMachine,
    entry_contract: &GbaMachineArm7tdmiPreparedStaticEntryContract,
    execution_image_entry: &super::arm7tdmi_prepared_execution_image_entry::GbaMachineArm7tdmiPreparedExecutionImageEntry,
    runtime_window_lease: &super::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    context: &'static str,
    prepared_run_step: Option<GbaMachineArm7tdmiActiveBlockTailRunStep>,
) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
    let Some(prepared_run_step) = prepared_run_step else {
        return Ok(None);
    };

    if !runtime_window_lease.allows_cycle_count(prepared_run_step.cycle_count()) {
        return Err(DolrusError::new(format!("gba machine {context} exceeded its runtime-window lease")));
    }

    if !execution_image_entry.allows_executed_instruction_count(prepared_run_step.executed_instruction_count()) {
        return Err(DolrusError::new(format!("gba machine {context} exceeded its descriptor instruction count")));
    }

    if execution_image_entry.requires_static_fallthrough_exit_validation(prepared_run_step.executed_instruction_count()) {
        entry_contract.validate_static_exit(machine, context)?;
    }

    Ok(Some(prepared_run_step))
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};
    use emulation_common_effect_graph_representations::EffectGraphMemoryEffectLayout;

    use super::super::arm7tdmi_prepared_execution_exit::GbaMachineArm7tdmiPreparedExecutionExitKind;
    use super::super::arm7tdmi_prepared_execution_image_entry::GbaMachineArm7tdmiPreparedExecutionBackendKind;
    use super::super::arm7tdmi_prepared_execution_image_entry::GbaMachineArm7tdmiPreparedExecutionImageEntry;
    use super::super::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
    use super::*;

    fn test_image_entry(
        descriptor_instruction_count: u16
    ) -> (
        GbaMachineArm7tdmiPreparedStaticEntryContract,
        GbaMachineArm7tdmiPreparedExecutionImageEntry,
        GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) {
        let runtime_window_lease = GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(16);
        let entry_contract = GbaMachineArm7tdmiPreparedStaticEntryContract::new(0x0800_0000, ArmExecutionMode::Thumb, 16, 2, 0x0800_0008);
        let exit_kind = if descriptor_instruction_count > entry_contract.op_count() {
            GbaMachineArm7tdmiPreparedExecutionExitKind::StaticBranch
        } else {
            GbaMachineArm7tdmiPreparedExecutionExitKind::StaticFallthrough
        };
        let execution_image_entry = entry_contract.prepared_execution_image_entry_with_descriptor_instruction_count(
            GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly,
            descriptor_instruction_count,
            exit_kind,
        );
        (entry_contract, execution_image_entry, runtime_window_lease)
    }

    fn validate_test_image_entry(
        machine: &GbaMachine,
        descriptor_instruction_count: u16,
        prepared_run_step: GbaMachineArm7tdmiActiveBlockTailRunStep,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let (entry_contract, execution_image_entry, runtime_window_lease) = test_image_entry(descriptor_instruction_count);
        validate_prepared_static_entry_image_run_contract(
            machine,
            &entry_contract,
            &execution_image_entry,
            &runtime_window_lease,
            "prepared static image entry",
            Some(prepared_run_step),
        )
    }

    #[test]
    fn run_contract_validator_requires_static_exit_for_completed_fallthrough_body() {
        let mut machine = GbaMachine::new().unwrap();
        machine
            .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0006))
            .unwrap();
        let prepared_run_step = GbaMachineArm7tdmiActiveBlockTailRunStep::new(5, 2, None);

        let validation = validate_test_image_entry(&machine, 2, prepared_run_step);

        assert!(validation.is_err());
    }

    #[test]
    fn run_contract_validator_allows_prefix_and_branch_exits_without_static_fallthrough_pc() {
        let mut machine = GbaMachine::new().unwrap();
        machine
            .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0006))
            .unwrap();
        let prefix_run_step = GbaMachineArm7tdmiActiveBlockTailRunStep::new(3, 1, None);
        let branch_run_step = GbaMachineArm7tdmiActiveBlockTailRunStep::new(7, 3, None);

        assert!(
            validate_test_image_entry(&machine, 2, prefix_run_step)
                .unwrap()
                .is_some()
        );
        assert!(
            validate_test_image_entry(&machine, 3, branch_run_step)
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn prepared_block_memory_backend_route_uses_layout_to_skip_probe_order() {
        assert_eq!(
            GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::for_entry(
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
                EffectGraphMemoryEffectLayout::copy(3, 1, 0, 4, 4, 0, 0),
            ),
            GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::ThumbSingleRegisterCopy
        );
        assert_eq!(
            GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::for_entry(
                ArmExecutionMode::Arm,
                GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
                EffectGraphMemoryEffectLayout::block_memory_with_kind(
                    emulation_common_effect_graph_representations::EffectGraphMemoryEffectKind::BlockRead,
                    13,
                    0b11,
                    0x10,
                    4,
                    2,
                )
            ),
            GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::ArmBlockTransfer
        );
        assert_eq!(
            GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::for_entry(
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
                EffectGraphMemoryEffectLayout::block_memory_with_kind(
                    emulation_common_effect_graph_representations::EffectGraphMemoryEffectKind::BlockWrite,
                    13,
                    0b11,
                    0x10,
                    4,
                    2,
                )
            ),
            GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::ThumbStoreMultiple
        );
        assert_eq!(
            GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::for_entry(
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
                EffectGraphMemoryEffectLayout::block_memory_with_kind(
                    emulation_common_effect_graph_representations::EffectGraphMemoryEffectKind::BlockRead,
                    13,
                    0b11,
                    0x10,
                    4,
                    2,
                )
            ),
            GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::ThumbLoadMultiple
        );
        assert_eq!(
            GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::for_entry(
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
                EffectGraphMemoryEffectLayout::none(),
            ),
            GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::ProbeOrder
        );
    }
}
