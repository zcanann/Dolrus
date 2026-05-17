use common_errors::DolrusError;

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
#[cfg(test)]
use super::arm7tdmi_effect_block::GbaMachineArm7tdmiExecutableEffectBlockRun;
use super::arm7tdmi_effect_block::{
    GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload, GbaMachineArm7tdmiPreparedMemoryEffectPayload, GbaMachineArm7tdmiPreparedMemoryEntryKind,
    GbaMachineArm7tdmiPreparedRegisterEffectPayload,
};
use super::arm7tdmi_prepared_block_memory_backend::GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt;
use super::arm7tdmi_prepared_dense_memory_backend::GbaMachineArm7tdmiPreparedTableInitRunAttempt;
use super::arm7tdmi_prepared_execution_image_entry::GbaMachineArm7tdmiPreparedExecutionBackendKind;
use super::arm7tdmi_prepared_register_backend::GbaMachineArm7tdmiPreparedRegisterRunAttempt;
#[cfg(test)]
use super::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticBlockEntrySource;
#[cfg(test)]
use super::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticExecutionBlockRunContract;
use super::arm7tdmi_prepared_static_entry_contract::{GbaMachineArm7tdmiPreparedStaticEntryContract, GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract};
use crate::gba_machine_arm7tdmi_performance_counters::{GbaMachineArm7tdmiPreparedEffectBlockEntryClass, GbaMachineArm7tdmiPreparedEffectBlockFallbackReason};

const fn prepared_memory_entry_class(memory_entry_kind: GbaMachineArm7tdmiPreparedMemoryEntryKind) -> GbaMachineArm7tdmiPreparedEffectBlockEntryClass {
    match memory_entry_kind {
        GbaMachineArm7tdmiPreparedMemoryEntryKind::None => GbaMachineArm7tdmiPreparedEffectBlockEntryClass::Unknown,
        GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory => GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory,
        GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory => GbaMachineArm7tdmiPreparedEffectBlockEntryClass::TableInit,
        GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory => GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory,
    }
}

fn prepared_memory_layout_is_copy_payload(memory_effect_layout: emulation_common_effect_graph_representations::EffectGraphMemoryEffectLayout) -> bool {
    !memory_effect_layout.is_block_effect()
        && memory_effect_layout.is_read_effect()
        && memory_effect_layout.is_write_effect()
        && memory_effect_layout.transfer_byte_count() >= 16
}

fn declined_prepared_memory_entry_fallback_reason(
    memory_entry_kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
    prepared_memory_payload: GbaMachineArm7tdmiPreparedMemoryEffectPayload,
    prepared_direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
) -> GbaMachineArm7tdmiPreparedEffectBlockFallbackReason {
    if memory_entry_kind == GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory
        && prepared_memory_payload.op_count() != 0
        && prepared_direct_memory_payload.op_count() != 0
    {
        return GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::RuntimeGuard;
    }
    GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::UnsupportedInstruction
}

impl GbaMachine {
    #[cfg(test)]
    pub(super) fn execute_prepared_static_execution_block_entry_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticExecutionBlockRunContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if !run_contract
            .execution_image_entry()
            .allows_prepared_execution(self, run_contract.runtime_window_lease())?
        {
            return Ok(None);
        }

        match run_contract.backend_kind() {
            GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly => self.execute_prepared_static_register_only_execution_block_entry_run(run_contract),
            GbaMachineArm7tdmiPreparedExecutionBackendKind::BlockMemory => self.execute_prepared_static_block_memory_execution_block_entry_run(run_contract),
        }
    }

    pub(super) fn execute_prepared_static_span_member_run_after_span_entry_guard(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        match run_contract.backend_kind() {
            GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly => self.execute_prepared_static_register_only_span_member_run(run_contract),
            GbaMachineArm7tdmiPreparedExecutionBackendKind::BlockMemory => self.execute_prepared_static_block_memory_span_member_run(run_contract),
        }
    }

    fn execute_prepared_static_register_only_span_member_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let entry_contract = run_contract.entry_contract();
        let instruction_address = entry_contract.instruction_address();
        if run_contract.execution_block_handle().is_dummy() {
            self.record_prepared_static_entry_runtime_reject_until_suppressed_for_entry_contract(entry_contract);
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason_with_class(
                    GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::SourceMismatch,
                    GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload,
                    instruction_address,
                );
            return Ok(None);
        }
        let prepared_register_payload = self.prepared_register_effect_payload_for_payload_handle(run_contract.prepared_register_payload_handle());
        if prepared_register_payload.op_count() != entry_contract.op_count() {
            self.record_prepared_static_entry_runtime_reject_until_suppressed_for_entry_contract(entry_contract);
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason_with_class(
                    GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::SourceMismatch,
                    GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload,
                    instruction_address,
                );
            return Ok(None);
        }
        let prepared_run_step = self.execute_prepared_static_register_only_effect_block_entry_contract_run(entry_contract, prepared_register_payload)?;
        validate_prepared_static_span_member_run_contract(self, run_contract, prepared_run_step)
    }

    fn execute_prepared_static_block_memory_span_member_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let entry_contract = run_contract.entry_contract();
        let instruction_address = entry_contract.instruction_address();
        let memory_entry_kind = run_contract.memory_entry_kind();
        if run_contract.execution_block_handle().is_dummy() || memory_entry_kind == GbaMachineArm7tdmiPreparedMemoryEntryKind::None {
            self.record_prepared_static_entry_runtime_reject_until_suppressed_for_entry_contract(entry_contract);
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason_with_class(
                    GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::SourceMismatch,
                    prepared_memory_entry_class(memory_entry_kind),
                    instruction_address,
                );
            return Ok(None);
        }
        let prepared_memory_payload = self.prepared_memory_effect_payload_for_payload_handle(run_contract.prepared_memory_payload_handle());
        let prepared_direct_memory_payload =
            self.prepared_direct_memory_effect_payload_for_payload_handle(run_contract.prepared_direct_memory_payload_handle());
        let prepared_run_step = self.execute_prepared_static_block_memory_effect_block_entry_contract_run(
            entry_contract,
            memory_entry_kind,
            prepared_memory_payload,
            prepared_direct_memory_payload,
        )?;
        validate_prepared_static_span_member_run_contract(self, run_contract, prepared_run_step)
    }

    #[cfg(test)]
    fn execute_prepared_static_register_only_execution_block_entry_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticExecutionBlockRunContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let entry_contract = run_contract.entry_contract();
        let instruction_address = entry_contract.instruction_address();
        let execution_block = run_contract.execution_block();
        if run_contract.execution_block_handle().is_dummy()
            || execution_block.register_tape() != GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(entry_contract.op_count())
        {
            self.record_prepared_static_entry_runtime_reject_until_suppressed_for_entry_contract(entry_contract);
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason_with_class(
                    GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::SourceMismatch,
                    GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload,
                    instruction_address,
                );
            return Ok(None);
        }
        let prepared_register_payload = self.prepared_register_effect_payload_for_payload_handle(execution_block.prepared_register_payload_handle());
        if prepared_register_payload.op_count() != entry_contract.op_count() {
            self.record_prepared_static_entry_runtime_reject_until_suppressed_for_entry_contract(entry_contract);
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason_with_class(
                    GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::SourceMismatch,
                    GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload,
                    instruction_address,
                );
            return Ok(None);
        }
        let prepared_run_step = self.execute_prepared_static_register_only_effect_block_entry_contract_run(entry_contract, prepared_register_payload)?;
        validate_prepared_static_execution_block_run_contract(self, run_contract, prepared_run_step)
    }

    #[cfg(test)]
    pub(super) fn execute_prepared_static_register_only_effect_block_entry_run(
        &mut self,
        prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
        max_cycle_count: u32,
        prepared_register_run_op_count: u16,
        static_exit_program_counter: u32,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let run_contract = GbaMachineArm7tdmiPreparedStaticEntryContract::new_from_source(
            prepared_static_source,
            max_cycle_count,
            prepared_register_run_op_count,
            static_exit_program_counter,
        );
        let prepared_register_payload = self.prepared_register_effect_payload_for_source(prepared_static_source);
        self.execute_prepared_static_register_only_effect_block_entry_contract_run(run_contract, prepared_register_payload)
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
                self.record_prepared_static_entry_runtime_reject_until_suppressed_for_entry_contract(run_contract);
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_fallback_reason_with_class(
                        reason,
                        GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload,
                        instruction_address,
                    );
                return Ok(None);
            }
            GbaMachineArm7tdmiPreparedRegisterRunAttempt::Declined => {}
        }

        self.record_prepared_static_entry_runtime_reject_until_suppressed_for_entry_contract(run_contract);
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_fallback_reason_with_class(
                GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::UnsupportedInstruction,
                GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload,
                instruction_address,
            );
        Ok(None)
    }

    #[cfg(test)]
    fn execute_prepared_static_block_memory_execution_block_entry_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticExecutionBlockRunContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let entry_contract = run_contract.entry_contract();
        let instruction_address = entry_contract.instruction_address();
        let execution_block = run_contract.execution_block();
        let prepared_memory_entry = execution_block.prepared_memory_entry();
        let memory_entry_kind = prepared_memory_entry.kind();
        if run_contract.execution_block_handle().is_dummy() || prepared_memory_entry.op_count() != entry_contract.op_count() {
            self.record_prepared_static_entry_runtime_reject_until_suppressed_for_entry_contract(entry_contract);
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason_with_class(
                    GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::SourceMismatch,
                    prepared_memory_entry_class(memory_entry_kind),
                    instruction_address,
                );
            return Ok(None);
        }
        let prepared_memory_payload = self.prepared_memory_effect_payload_for_payload_handle(execution_block.prepared_memory_payload_handle());
        let prepared_direct_memory_payload =
            self.prepared_direct_memory_effect_payload_for_payload_handle(execution_block.prepared_direct_memory_payload_handle());
        let prepared_run_step = self.execute_prepared_static_block_memory_effect_block_entry_contract_run(
            entry_contract,
            memory_entry_kind,
            prepared_memory_payload,
            prepared_direct_memory_payload,
        )?;
        validate_prepared_static_execution_block_run_contract(self, run_contract, prepared_run_step)
    }

    #[cfg(test)]
    pub(super) fn execute_prepared_static_block_memory_effect_block_entry_run(
        &mut self,
        prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
        max_cycle_count: u32,
        memory_entry_kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
        prepared_block_memory_op_count: u16,
        static_exit_program_counter: u32,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let run_contract = GbaMachineArm7tdmiPreparedStaticEntryContract::new_from_source(
            prepared_static_source,
            max_cycle_count,
            prepared_block_memory_op_count,
            static_exit_program_counter,
        );
        let prepared_memory_payload = self.prepared_memory_effect_payload_for_source(prepared_static_source);
        let prepared_direct_memory_payload = self.prepared_direct_memory_effect_payload_for_source(prepared_static_source);
        self.execute_prepared_static_block_memory_effect_block_entry_contract_run(
            run_contract,
            memory_entry_kind,
            prepared_memory_payload,
            prepared_direct_memory_payload,
        )
    }

    fn execute_prepared_static_block_memory_effect_block_entry_contract_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        memory_entry_kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
        prepared_memory_payload: GbaMachineArm7tdmiPreparedMemoryEffectPayload,
        prepared_direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let instruction_address = run_contract.instruction_address();
        let max_cycle_count = run_contract.max_cycle_count();
        let prepared_block_memory_op_count = run_contract.op_count();
        let entry_class = prepared_memory_entry_class(memory_entry_kind);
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
        if !matches!(memory_entry_kind, GbaMachineArm7tdmiPreparedMemoryEntryKind::None) {
            if prepared_memory_payload.op_count() != 0
                && (prepared_memory_payload.kind() != memory_entry_kind || prepared_memory_payload.op_count() != run_contract.op_count())
            {
                self.record_prepared_static_entry_runtime_reject_until_suppressed_for_entry_contract(run_contract);
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_fallback_reason_with_class(
                        GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::SourceMismatch,
                        entry_class,
                        instruction_address,
                    );
                return Ok(None);
            }
            let memory_effect_layout = prepared_memory_payload.memory_effect_layout();
            let exit_contract = prepared_memory_payload.exit_contract();
            match memory_entry_kind {
                GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory => {
                    if let Some(prepared_run_step) =
                        self.try_execute_prepared_static_direct_memory_layout_effect_block_entry_run(run_contract, memory_effect_layout, exit_contract)?
                    {
                        return Ok(Some(prepared_run_step));
                    }
                    if let Some(prepared_run_step) = self.try_execute_prepared_static_composed_direct_memory_layout_effect_block_entry_run(
                        run_contract,
                        memory_effect_layout,
                        prepared_direct_memory_payload,
                        exit_contract,
                    )? {
                        return Ok(Some(prepared_run_step));
                    }
                }
                GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory => {
                    match self.try_execute_prepared_static_thumb_single_register_block_copy_effect_block_entry_run(
                        run_contract,
                        memory_effect_layout,
                        exit_contract,
                    )? {
                        GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Executed(prepared_run_step) => return Ok(Some(prepared_run_step)),
                        GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Rejected(reason) => {
                            self.arm7tdmi_performance_counters
                                .record_prepared_effect_block_entry_fallback_reason_with_class(reason, entry_class, instruction_address);
                            return Ok(None);
                        }
                        GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Declined => {}
                    }
                    if let Some(prepared_run_step) =
                        self.try_execute_prepared_static_arm_block_transfer_layout_effect_block_entry_run(run_contract, memory_effect_layout)?
                    {
                        return Ok(Some(prepared_run_step));
                    }
                    match self.try_execute_prepared_static_thumb_store_multiple_layout_effect_block_entry_run(run_contract, memory_effect_layout)? {
                        GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Executed(prepared_run_step) => return Ok(Some(prepared_run_step)),
                        GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Rejected(reason) => {
                            self.arm7tdmi_performance_counters
                                .record_prepared_effect_block_entry_fallback_reason_with_class(reason, entry_class, instruction_address);
                            return Ok(None);
                        }
                        GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Declined => {}
                    }
                    match self.try_execute_prepared_static_thumb_load_multiple_layout_effect_block_entry_run(
                        run_contract,
                        memory_effect_layout,
                        exit_contract,
                    )? {
                        GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Executed(prepared_run_step) => return Ok(Some(prepared_run_step)),
                        GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Rejected(reason) => {
                            self.arm7tdmi_performance_counters
                                .record_prepared_effect_block_entry_fallback_reason_with_class(reason, entry_class, instruction_address);
                            return Ok(None);
                        }
                        GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Declined => {}
                    }
                }
                GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory => {
                    match self.try_execute_prepared_static_table_init_effect_block_entry_run(run_contract, memory_effect_layout)? {
                        GbaMachineArm7tdmiPreparedTableInitRunAttempt::Executed(prepared_run_step) => return Ok(Some(prepared_run_step)),
                        GbaMachineArm7tdmiPreparedTableInitRunAttempt::Rejected(reason) => {
                            self.arm7tdmi_performance_counters
                                .record_prepared_effect_block_entry_fallback_reason_with_class(reason, entry_class, instruction_address);
                            return Ok(None);
                        }
                        GbaMachineArm7tdmiPreparedTableInitRunAttempt::Declined => {}
                    }
                    if let Some(prepared_run_step) = self.try_execute_prepared_static_bulk_memory_effect_block_entry_run(run_contract)? {
                        return Ok(Some(prepared_run_step));
                    }
                }
                GbaMachineArm7tdmiPreparedMemoryEntryKind::None => {}
            }
        }

        if memory_entry_kind == GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory
            && prepared_memory_layout_is_copy_payload(prepared_memory_payload.memory_effect_layout())
        {
            self.record_prepared_static_entry_runtime_reject_for_entry_contract(run_contract);
        } else {
            self.record_prepared_static_entry_runtime_reject_until_suppressed_for_entry_contract(run_contract);
        }
        let fallback_reason = declined_prepared_memory_entry_fallback_reason(memory_entry_kind, prepared_memory_payload, prepared_direct_memory_payload);
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_fallback_reason_with_class(fallback_reason, entry_class, instruction_address);
        Ok(None)
    }
}

#[cfg(test)]
fn validate_prepared_static_execution_block_run_contract(
    machine: &GbaMachine,
    run_contract: GbaMachineArm7tdmiPreparedStaticExecutionBlockRunContract,
    prepared_run_step: Option<GbaMachineArm7tdmiActiveBlockTailRunStep>,
) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
    validate_prepared_static_entry_image_run_contract(
        machine,
        run_contract.entry_contract(),
        run_contract.execution_image_entry(),
        run_contract.runtime_window_lease(),
        "prepared static execution block",
        prepared_run_step,
    )
}

fn validate_prepared_static_span_member_run_contract(
    machine: &GbaMachine,
    run_contract: GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract,
    prepared_run_step: Option<GbaMachineArm7tdmiActiveBlockTailRunStep>,
) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
    validate_prepared_static_entry_image_run_contract(
        machine,
        run_contract.entry_contract(),
        run_contract.execution_image_entry(),
        run_contract.runtime_window_lease(),
        "prepared static span member",
        prepared_run_step,
    )
}

fn validate_prepared_static_entry_image_run_contract(
    machine: &GbaMachine,
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    execution_image_entry: super::arm7tdmi_prepared_execution_image_entry::GbaMachineArm7tdmiPreparedExecutionImageEntry,
    runtime_window_lease: super::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease,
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
    use common_types::ArenaHandle;
    use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

    use super::super::arm7tdmi_effect_block::GbaMachineArm7tdmiExecutionBlock;
    use super::super::arm7tdmi_prepared_execution_image_entry::GbaMachineArm7tdmiPreparedExecutionBackendKind;
    use super::super::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
    use super::super::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticBlockEntrySource;
    use super::*;

    fn test_run_contract(descriptor_instruction_count: u16) -> GbaMachineArm7tdmiPreparedStaticExecutionBlockRunContract {
        let prepared_static_source = GbaMachineArm7tdmiPreparedStaticBlockEntrySource::new(0x0800_0000, ArmExecutionMode::Thumb, ArenaHandle::dummy());

        GbaMachineArm7tdmiPreparedStaticExecutionBlockRunContract::new_with_source_and_descriptor_instruction_count(
            GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly,
            prepared_static_source,
            GbaMachineArm7tdmiExecutionBlock::default(),
            GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(16),
            2,
            descriptor_instruction_count,
            0x0800_0008,
        )
    }

    #[test]
    fn run_contract_validator_requires_static_exit_for_completed_fallthrough_body() {
        let mut machine = GbaMachine::new().unwrap();
        machine
            .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0006))
            .unwrap();
        let prepared_run_step = GbaMachineArm7tdmiActiveBlockTailRunStep::new(5, 2, None);

        let validation = validate_prepared_static_execution_block_run_contract(&machine, test_run_contract(2), Some(prepared_run_step));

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
            validate_prepared_static_execution_block_run_contract(&machine, test_run_contract(2), Some(prefix_run_step))
                .unwrap()
                .is_some()
        );
        assert!(
            validate_prepared_static_execution_block_run_contract(&machine, test_run_contract(3), Some(branch_run_step))
                .unwrap()
                .is_some()
        );
    }
}
