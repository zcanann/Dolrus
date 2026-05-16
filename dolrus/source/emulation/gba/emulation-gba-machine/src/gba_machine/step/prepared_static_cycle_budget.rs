use common_types::ArenaHandle;

use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedMemoryEffectPayload;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticBlockEntrySource;

pub(super) fn prepared_static_min_cycle_budget(
    machine: &GbaMachine,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
) -> u32 {
    let execution_block_handle = prepared_static_source.execution_block_handle();
    let runtime_min_cycle_count = machine.prepared_static_runtime_min_cycle_count_for_source(prepared_static_source);
    let prepared_memory_entry = machine
        .execution_block_for_execution_block_handle(execution_block_handle)
        .prepared_memory_entry();
    let remaining_op_count = prepared_memory_entry.op_count();
    if remaining_op_count == 0 {
        u32::from(prepared_static_register_op_count_for_execution_block_handle(machine, execution_block_handle)).max(runtime_min_cycle_count)
    } else {
        let memory_entry_kind = prepared_memory_entry.kind();
        let payload = prepared_static_memory_payload_for_execution_block(machine, execution_block_handle);
        let layout = payload.memory_effect_layout();
        let memory_cycle_floor = if payload.kind() == memory_entry_kind && layout.is_known() {
            if !layout.is_block_effect() && layout.is_read_effect() && layout.is_write_effect() {
                layout.transfer_count().saturating_mul(8)
            } else if layout.is_block_effect() || layout.is_read_effect() || layout.is_write_effect() {
                layout.transfer_count()
            } else {
                0
            }
        } else {
            0
        };
        let direct_memory_first_op_cycle_floor = machine
            .prepared_static_direct_memory_first_op_cycle_floor_for_source(prepared_static_source, memory_entry_kind, payload)
            .unwrap_or(0);
        u32::from(remaining_op_count)
            .saturating_add(memory_cycle_floor)
            .max(direct_memory_first_op_cycle_floor)
            .max(runtime_min_cycle_count)
    }
}

pub(super) fn prepared_static_entry_op_count_for_source(
    machine: &GbaMachine,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
) -> u16 {
    let execution_block_handle = prepared_static_source.execution_block_handle();
    let memory_op_count = prepared_static_memory_op_count_for_execution_block_handle(machine, execution_block_handle);
    if memory_op_count != 0 {
        memory_op_count
    } else {
        prepared_static_register_op_count_for_execution_block_handle(machine, execution_block_handle)
    }
}

fn prepared_static_register_op_count_for_execution_block_handle(
    machine: &GbaMachine,
    execution_block_handle: ArenaHandle,
) -> u16 {
    let execution_block = machine.execution_block_for_execution_block_handle(execution_block_handle);
    machine
        .prepared_register_effect_payload_for_payload_handle(execution_block.prepared_register_payload_handle())
        .op_count()
}

fn prepared_static_memory_op_count_for_execution_block_handle(
    machine: &GbaMachine,
    execution_block_handle: ArenaHandle,
) -> u16 {
    machine
        .execution_block_for_execution_block_handle(execution_block_handle)
        .prepared_memory_entry()
        .op_count()
}

fn prepared_static_memory_payload_for_execution_block(
    machine: &GbaMachine,
    execution_block_handle: ArenaHandle,
) -> GbaMachineArm7tdmiPreparedMemoryEffectPayload {
    let execution_block = machine.execution_block_for_execution_block_handle(execution_block_handle);
    machine.prepared_memory_effect_payload_for_payload_handle(execution_block.prepared_memory_payload_handle())
}
