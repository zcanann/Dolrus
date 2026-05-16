use common_errors::DolrusError;
use emulation_arm_core::ArmExecutionMode;

use super::{GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT, GbaMachineArm7tdmiInstructionExecutionSource};
use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use crate::gba_machine::arm7tdmi_effect_block::{GbaMachineArm7tdmiExecutionBlock, GbaMachineArm7tdmiPreparedExecutionBlockSpan};
use crate::gba_machine::arm7tdmi_prepared_execution_image_entry::GbaMachineArm7tdmiPreparedExecutionBackendKind;
use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract;

fn prepared_static_execution_block_span_for_instruction_source(
    machine: &GbaMachine,
    instruction_source: GbaMachineArm7tdmiInstructionExecutionSource,
) -> GbaMachineArm7tdmiPreparedExecutionBlockSpan {
    match instruction_source {
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticRegisterBlockEntry {
            instruction_address,
            execution_mode,
            execution_block_handle,
            ..
        }
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockMemoryEntry {
            instruction_address,
            execution_mode,
            execution_block_handle,
            ..
        } => machine.static_prepared_execution_block_span_for_execution_address_and_handle(
            instruction_address,
            execution_mode,
            execution_block_handle,
            GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT,
        ),
        _ => GbaMachineArm7tdmiPreparedExecutionBlockSpan::default(),
    }
}

fn prepared_static_execution_block_backend_kind(execution_block: GbaMachineArm7tdmiExecutionBlock) -> GbaMachineArm7tdmiPreparedExecutionBackendKind {
    if execution_block.prepared_memory_entry().op_count() != 0 {
        GbaMachineArm7tdmiPreparedExecutionBackendKind::BlockMemory
    } else {
        GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly
    }
}

fn prepared_static_execution_block_op_count(
    machine: &GbaMachine,
    execution_block: GbaMachineArm7tdmiExecutionBlock,
) -> u16 {
    let block_op_count = execution_block.prepared_static_entry_op_count();
    if block_op_count != 0 {
        return block_op_count;
    }

    machine
        .prepared_register_effect_payload_for_payload_handle(execution_block.prepared_register_payload_handle())
        .op_count()
}

fn prepared_static_execution_block_descriptor_instruction_count(
    machine: &GbaMachine,
    execution_block: GbaMachineArm7tdmiExecutionBlock,
    op_count: u16,
) -> u16 {
    let exit_contract = if execution_block.prepared_memory_entry().op_count() != 0 {
        machine
            .prepared_memory_effect_payload_for_payload_handle(execution_block.prepared_memory_payload_handle())
            .exit_contract()
    } else {
        machine
            .prepared_register_effect_payload_for_payload_handle(execution_block.prepared_register_payload_handle())
            .exit_contract()
    };
    if exit_contract.has_dynamic_exit() {
        op_count.saturating_add(1)
    } else {
        op_count
    }
}

fn prepared_static_instruction_source_entry_parts(instruction_source: GbaMachineArm7tdmiInstructionExecutionSource) -> Option<(u32, ArmExecutionMode, u32)> {
    match instruction_source {
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticRegisterBlockEntry {
            instruction_address,
            execution_mode,
            static_exit_program_counter,
            ..
        }
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockMemoryEntry {
            instruction_address,
            execution_mode,
            static_exit_program_counter,
            ..
        } => Some((instruction_address, execution_mode, static_exit_program_counter)),
        _ => None,
    }
}

pub(super) fn prepared_static_execution_block_span_run_contract_for_instruction_source(
    machine: &GbaMachine,
    instruction_source: GbaMachineArm7tdmiInstructionExecutionSource,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract> {
    let Some((entry_instruction_address, execution_mode, entry_static_exit_program_counter)) =
        prepared_static_instruction_source_entry_parts(instruction_source)
    else {
        return None;
    };
    let span = prepared_static_execution_block_span_for_instruction_source(machine, instruction_source);
    if span.first_handle().is_dummy() || span.is_empty() || !runtime_window_lease.has_cycle_budget() {
        return None;
    }
    Some(GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract::new(
        span,
        entry_instruction_address,
        execution_mode,
        runtime_window_lease,
        entry_static_exit_program_counter,
    ))
}

pub(super) fn execute_prepared_static_execution_block_span_run(
    machine: &mut GbaMachine,
    span_run_contract: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
    let span = span_run_contract.span();
    let runtime_window_lease = span_run_contract.runtime_window_lease();
    if span.is_empty() || !runtime_window_lease.has_cycle_budget() {
        return Ok(None);
    }

    let execution_mode = span_run_contract.execution_mode();
    let mut total_cycle_count = 0_u32;
    let mut total_executed_instruction_count = 0_u32;
    let mut executed_block_count = 0_u16;
    let mut block_op_offset = 0_u16;
    let mut requires_runtime_flush_after_read = false;
    let mut requires_post_instruction_dma_service = false;
    let mut audio_mmio_replay_step = None;
    for handle_offset in 0..span.count() {
        let instruction_address = span_run_contract.instruction_address_for_block_offset(block_op_offset)?;
        let span_handle = span.handle_at_offset(handle_offset);
        let execution_block_handle = if span_handle.is_dummy() {
            machine.execution_block_handle_for_execution_address(instruction_address, execution_mode)
        } else {
            span_handle
        };
        if execution_block_handle.is_dummy() {
            break;
        }
        let execution_block = machine.execution_block_for_execution_block_handle(execution_block_handle);
        let op_count = prepared_static_execution_block_op_count(machine, execution_block);
        if op_count == 0 {
            break;
        }
        let Some(remaining_cycle_budget) = runtime_window_lease
            .cycle_budget()
            .checked_sub(total_cycle_count)
        else {
            break;
        };
        if remaining_cycle_budget == 0 {
            break;
        }
        let run_contract = span_run_contract.block_run_contract(
            prepared_static_execution_block_backend_kind(execution_block),
            execution_block_handle,
            execution_block,
            block_op_offset,
            op_count,
            prepared_static_execution_block_descriptor_instruction_count(machine, execution_block, op_count),
            remaining_cycle_budget,
        )?;
        let Some(prepared_run_step) = machine.execute_prepared_static_execution_block_entry_run(run_contract)? else {
            if total_executed_instruction_count == 0 {
                return Ok(None);
            }
            break;
        };
        let run_cycle_count = prepared_run_step.cycle_count();
        if run_cycle_count == 0 {
            return Err(DolrusError::new(
                "gba machine ARM7TDMI timing recorded a zero-cycle prepared static execution block span member",
            ));
        }
        let member_preceding_cycle_count = total_cycle_count;
        total_cycle_count = total_cycle_count
            .checked_add(run_cycle_count)
            .ok_or_else(|| DolrusError::new("gba machine prepared static execution block span cycle count overflowed"))?;
        total_executed_instruction_count = total_executed_instruction_count
            .checked_add(prepared_run_step.executed_instruction_count())
            .ok_or_else(|| DolrusError::new("gba machine prepared static execution block span instruction count overflowed"))?;
        executed_block_count = executed_block_count
            .checked_add(1)
            .ok_or_else(|| DolrusError::new("gba machine prepared static execution block span block count overflowed"))?;
        machine.record_prepared_static_entry_runtime_success_for_execution_address(instruction_address, execution_mode, run_cycle_count);
        requires_runtime_flush_after_read = prepared_run_step.requires_runtime_flush_after_read();
        requires_post_instruction_dma_service = prepared_run_step.requires_post_instruction_dma_service();
        if let Some(member_audio_mmio_replay_step) = prepared_run_step.audio_mmio_replay_step() {
            audio_mmio_replay_step = Some(
                member_audio_mmio_replay_step
                    .with_preceding_cycle_count_offset(member_preceding_cycle_count)
                    .ok_or_else(|| DolrusError::new("gba machine prepared static execution block span audio MMIO replay cycle offset overflowed"))?,
            );
        }
        if requires_runtime_flush_after_read || requires_post_instruction_dma_service {
            break;
        }
        if prepared_run_step.executed_instruction_count() != u32::from(op_count) {
            break;
        }
        let Some(next_block_op_offset) = block_op_offset.checked_add(op_count) else {
            break;
        };
        block_op_offset = next_block_op_offset;
    }

    if total_executed_instruction_count == 0 {
        return Ok(None);
    }

    machine
        .arm7tdmi_performance_counters
        .record_prepared_static_execution_block_span_run(executed_block_count, total_executed_instruction_count);

    if requires_runtime_flush_after_read {
        if let Some(audio_mmio_replay_step) = audio_mmio_replay_step {
            return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_audio_mmio_replay_runtime_flush(
                total_cycle_count,
                total_executed_instruction_count,
                None,
                audio_mmio_replay_step,
            )));
        }
        if requires_post_instruction_dma_service {
            return Ok(Some(
                GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_runtime_flush_after_read_and_post_instruction_dma_service(
                    total_cycle_count,
                    total_executed_instruction_count,
                    None,
                ),
            ));
        }
        return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_runtime_flush_after_read(
            total_cycle_count,
            total_executed_instruction_count,
            None,
        )));
    }
    if requires_post_instruction_dma_service {
        return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_post_instruction_dma_service(
            total_cycle_count,
            total_executed_instruction_count,
            None,
        )));
    }

    Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
        total_cycle_count,
        total_executed_instruction_count,
        None,
    )))
}
