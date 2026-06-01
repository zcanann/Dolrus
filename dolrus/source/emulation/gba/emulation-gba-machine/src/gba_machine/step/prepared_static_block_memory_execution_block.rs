use common_errors::DolrusError;
use common_types::ArenaHandle;
use emulation_arm_arm7tdmi::{Arm7tdmiMemoryAccessWidth, Arm7tdmiThumbBlockDataTransferRegisterWalkPlan};
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};
use emulation_arm_interpreter::prepare_program_counter_for_control_transfer;
use emulation_common_effect_graph_representations::{EffectGraphMemoryEffectLayout, EffectGraphPreparedExitContract};

use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use crate::gba_machine::arm7tdmi_block_transfer_address::{
    checked_thumb_block_transfer_word_address, direct_safe_arm_block_transfer_start_address, direct_safe_arm_block_transfer_writeback_value,
    trusted_thumb_block_transfer_word_address,
};
use crate::gba_machine::arm7tdmi_block_transfer_surface_set::{
    empty_direct_safe_thumb_block_transfer_load_proofs, empty_direct_safe_thumb_block_transfer_store_surfaces,
};
use crate::gba_machine::arm7tdmi_effect_block::{
    GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute, GbaMachineArm7tdmiPreparedExecutionBlockSpanMember, GbaMachineArm7tdmiPreparedMemoryEntryKind,
};
use crate::gba_machine::arm7tdmi_instruction_addressing::{advance_program_counter_for_sequential_execution, instruction_address_for_execution};
use crate::gba_machine::arm7tdmi_prepared_block_memory_backend::{
    GbaMachineArm7tdmiPreparedStaticArmBlockTransferRunFacts, GbaMachineArm7tdmiPreparedStaticThumbBlockTransferRunFacts,
    GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterBlockCopyRunContract, GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterBlockCopyRunFacts,
    GbaMachineArm7tdmiPreparedStaticThumbStoreMultipleRunContract,
};
use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::{
    GbaMachineArm7tdmiPreparedStaticBlockEntrySource, GbaMachineArm7tdmiPreparedStaticEntryContract,
};
use crate::gba_machine::arm7tdmi_prepared_static_execution_block_trusted_exit::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit, trusted_static_exit_for_execution_block_member,
};
use crate::gba_machine::arm7tdmi_timing::{
    GbaMachineArm7tdmiFetchKind, GbaMachineArm7tdmiInstructionCycleCounter, direct_safe_load_block_transfer_materialized_instruction_timing_outcome,
    direct_safe_load_single_word_block_transfer_materialized_instruction_timing_outcome,
    direct_safe_store_block_transfer_materialized_instruction_timing_outcome,
    direct_safe_store_single_word_block_transfer_materialized_instruction_timing_outcome,
};
use crate::gba_machine_arm7tdmi_performance_counters::GbaMachineArm7tdmiPreparedEffectBlockEntryClass;
use crate::gba_machine_arm7tdmi_performance_counters::GbaMachineArm7tdmiPreparedEffectBlockFallbackReason;

use super::GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT;
use super::prepared_static_cycle_budget::prepared_static_min_cycle_budget_for_span_member_within_cycle_budget;
use super::prepared_static_execution_block_run_facts::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts, complete_prepared_static_execution_block_single_entry_run,
    record_prepared_static_execution_block_entry_run_facts,
};
use super::prepared_static_execution_block_run_step::GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep;

const GBA_ARM7TDMI_PREPARED_STATIC_BLOCK_MEMORY_EXECUTION_BLOCK_MAX_ENTRY_COUNT: usize = GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT as usize;
#[cfg(any(test, debug_assertions))]
const THUMB_BLOCK_TRANSFER_OPCODE_MASK: u16 = 0xF800;
#[cfg(any(test, debug_assertions))]
const THUMB_LOAD_MULTIPLE_OPCODE_BITS: u16 = 0xC800;
#[cfg(any(test, debug_assertions))]
const THUMB_STORE_MULTIPLE_OPCODE_BITS: u16 = 0xC000;
const THUMB_BLOCK_DATA_TRANSFER_TARGET_MASK: u32 = 0xFFFF_FFFE;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRunContract {
    payload_handle: ArenaHandle,
    entry_count: u16,
    execution_route: GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute,
    thumb_single_register_copy_loop_run_parts: Option<GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterCopyLoopRunParts>,
    thumb_store_multiple_loop_run_parts: Option<GbaMachineArm7tdmiPreparedStaticThumbStoreMultipleLoopRunParts>,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::gba_machine) struct GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockPayload {
    entry_runs:
        [GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockEntryRunContract; GBA_ARM7TDMI_PREPARED_STATIC_BLOCK_MEMORY_EXECUTION_BLOCK_MAX_ENTRY_COUNT],
    entry_count: u16,
    execution_route: GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute {
    #[default]
    GenericEntries,
    ThumbLoadMultipleDirectSafeChain,
    ThumbSingleRegisterCopyDirectSafeChain,
    ThumbSingleRegisterCopyLoop,
    ThumbStoreMultipleDirectSafeChain,
    ThumbStoreMultipleLoop,
    ThumbStoreMultipleChain,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockEntryRunContract {
    entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    memory_effect_layout: EffectGraphMemoryEffectLayout,
    block_memory_backend_route: GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute,
    exit_contract: EffectGraphPreparedExitContract,
    arm_block_transfer_run_facts: GbaMachineArm7tdmiPreparedStaticArmBlockTransferRunFacts,
    thumb_block_transfer_run_facts: GbaMachineArm7tdmiPreparedStaticThumbBlockTransferRunFacts,
    thumb_single_register_block_copy_run_facts: GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterBlockCopyRunFacts,
    trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>,
    op_count: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterCopyLoopRunParts {
    entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    copy_run_contract: GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterBlockCopyRunContract,
    trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>,
    op_count: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiPreparedStaticThumbStoreMultipleLoopRunParts {
    entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    store_multiple_run_contract: GbaMachineArm7tdmiPreparedStaticThumbStoreMultipleRunContract,
    trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>,
    op_count: u16,
}

impl GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockEntryRunContract {
    fn from_entry_source_after_entry_source_guard(
        machine: &GbaMachine,
        entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
        ignore_execution_diagnostics: bool,
    ) -> Option<Self> {
        let entry_member = entry_source.entry_member();
        if entry_member.is_dummy()
            || entry_member.block_op_offset() != 0
            || entry_member.memory_entry_kind() != GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory
        {
            return None;
        }

        let op_count = entry_member.op_count();
        if op_count == 0 {
            return None;
        }
        let trusted_static_exit = trusted_static_exit_for_execution_block_member(entry_member);
        let memory_effect_layout = entry_member.memory_effect_layout();
        let block_memory_backend_route = entry_member.block_memory_backend_route();
        let exit_contract = entry_member.exit_contract();
        let arm_block_transfer_run_facts = if block_memory_backend_route == GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::ArmBlockTransfer {
            if ignore_execution_diagnostics {
                machine.prepared_static_arm_block_transfer_run_facts_for_execution_block_payload_import(
                    entry_member.execution_mode(),
                    op_count,
                    memory_effect_layout,
                )
            } else {
                machine.prepared_static_arm_block_transfer_run_facts(entry_member.execution_mode(), op_count, memory_effect_layout)
            }
        } else {
            GbaMachineArm7tdmiPreparedStaticArmBlockTransferRunFacts::default()
        };
        let thumb_block_transfer_run_facts = match block_memory_backend_route {
            GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::ThumbLoadMultiple | GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::ThumbStoreMultiple => {
                if ignore_execution_diagnostics {
                    machine.prepared_static_thumb_block_transfer_run_facts_for_execution_block_payload_import(
                        entry_member.instruction_address(),
                        entry_member.execution_mode(),
                        op_count,
                        memory_effect_layout,
                        exit_contract,
                    )
                } else {
                    machine.prepared_static_thumb_block_transfer_run_facts(
                        entry_member.instruction_address(),
                        entry_member.execution_mode(),
                        op_count,
                        memory_effect_layout,
                        exit_contract,
                    )
                }
            }
            _ => GbaMachineArm7tdmiPreparedStaticThumbBlockTransferRunFacts::default(),
        };
        let thumb_single_register_block_copy_run_facts =
            if block_memory_backend_route == GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::ThumbSingleRegisterCopy {
                if ignore_execution_diagnostics {
                    machine
                        .prepared_static_thumb_single_register_block_copy_run_facts_for_execution_block_payload_import(
                            entry_member.instruction_address(),
                            entry_member.execution_mode(),
                            op_count,
                            memory_effect_layout,
                            exit_contract,
                        )
                        .unwrap_or_default()
                } else {
                    machine
                        .prepared_static_thumb_single_register_block_copy_run_facts(
                            entry_member.instruction_address(),
                            entry_member.execution_mode(),
                            op_count,
                            memory_effect_layout,
                            exit_contract,
                        )
                        .unwrap_or_default()
                }
            } else {
                GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterBlockCopyRunFacts::default()
            };
        let successor_source_after_entry_completion = if entry_source.can_extend_span() {
            machine.static_prepared_execution_block_successor_source_for_member(entry_member)
        } else {
            None
        };

        Some(Self {
            entry_source,
            span_member: entry_member,
            entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract::trusted_execution_block_member_after_entry_guard_with_cycle_budget(entry_member, 0),
            memory_effect_layout,
            block_memory_backend_route,
            exit_contract,
            arm_block_transfer_run_facts,
            thumb_block_transfer_run_facts,
            thumb_single_register_block_copy_run_facts,
            trusted_static_exit: trusted_static_exit.map(|trusted_static_exit| {
                successor_source_after_entry_completion
                    .filter(|successor_source| {
                        successor_source.instruction_address() == trusted_static_exit.instruction_address()
                            && successor_source.execution_mode() == trusted_static_exit.execution_mode()
                    })
                    .map_or(trusted_static_exit, |successor_source| {
                        trusted_static_exit.with_successor_source(successor_source)
                    })
            }),
            op_count,
        })
    }

    fn entry_contract(
        &self,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> GbaMachineArm7tdmiPreparedStaticEntryContract {
        self.entry_contract
            .with_max_cycle_count(runtime_window_lease.cycle_budget())
    }

    fn matches_current_execution_source(
        &self,
        machine: &GbaMachine,
    ) -> Result<bool, DolrusError> {
        self.matches_register_file_execution_source(&machine.arm7tdmi_register_file)
    }

    fn matches_register_file_execution_source(
        &self,
        register_file: &ArmRegisterFile,
    ) -> Result<bool, DolrusError> {
        let execution_mode = register_file.program_status_register().execution_mode();
        if execution_mode != self.entry_source.execution_mode() {
            return Ok(false);
        }
        Ok(instruction_address_for_execution(register_file, execution_mode)? == self.entry_source.instruction_address())
    }

    fn trusted_static_exit_for_run(
        &self,
        machine: &GbaMachine,
        prepared_run_step: &GbaMachineArm7tdmiActiveBlockTailRunStep,
    ) -> Result<(Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>, u16), DolrusError> {
        trusted_static_exit_for_block_memory_run(machine, prepared_run_step, self.entry_source, self.trusted_static_exit, self.op_count)
    }
}

impl GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterCopyLoopRunParts {
    fn matches_current_execution_source(
        self,
        machine: &GbaMachine,
    ) -> Result<bool, DolrusError> {
        prepared_static_block_entry_source_matches_current_execution(machine, self.entry_source)
    }

    fn trusted_static_exit_for_run(
        self,
        machine: &GbaMachine,
        prepared_run_step: &GbaMachineArm7tdmiActiveBlockTailRunStep,
    ) -> Result<(Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>, u16), DolrusError> {
        trusted_static_exit_for_block_memory_run(machine, prepared_run_step, self.entry_source, self.trusted_static_exit, self.op_count)
    }
}

impl GbaMachineArm7tdmiPreparedStaticThumbStoreMultipleLoopRunParts {
    fn matches_current_execution_source(
        self,
        machine: &GbaMachine,
    ) -> Result<bool, DolrusError> {
        prepared_static_block_entry_source_matches_current_execution(machine, self.entry_source)
    }

    fn trusted_static_exit_for_run(
        self,
        machine: &GbaMachine,
        prepared_run_step: &GbaMachineArm7tdmiActiveBlockTailRunStep,
    ) -> Result<(Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>, u16), DolrusError> {
        trusted_static_exit_for_block_memory_run(machine, prepared_run_step, self.entry_source, self.trusted_static_exit, self.op_count)
    }
}

fn prepared_static_block_entry_source_matches_current_execution(
    machine: &GbaMachine,
    entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
) -> Result<bool, DolrusError> {
    let execution_mode = machine
        .arm7tdmi_register_file
        .program_status_register()
        .execution_mode();
    if execution_mode != entry_source.execution_mode() {
        return Ok(false);
    }
    Ok(instruction_address_for_execution(&machine.arm7tdmi_register_file, execution_mode)? == entry_source.instruction_address())
}

fn trusted_static_exit_for_block_memory_run(
    machine: &GbaMachine,
    prepared_run_step: &GbaMachineArm7tdmiActiveBlockTailRunStep,
    entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>,
    op_count: u16,
) -> Result<(Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>, u16), DolrusError> {
    if prepared_run_step.executed_instruction_count() == u32::from(op_count) {
        return Ok((trusted_static_exit, op_count));
    }
    if prepared_run_step.executed_instruction_count() < u32::from(op_count) {
        return Ok((None, op_count));
    }
    let execution_mode = machine
        .arm7tdmi_register_file
        .program_status_register()
        .execution_mode();
    if execution_mode != entry_source.execution_mode()
        || instruction_address_for_execution(&machine.arm7tdmi_register_file, execution_mode)? != entry_source.instruction_address()
    {
        return Ok((None, op_count));
    }
    let Ok(executed_instruction_count) = u16::try_from(prepared_run_step.executed_instruction_count()) else {
        return Ok((None, op_count));
    };
    let static_exit_program_counter = entry_source.instruction_address().wrapping_add(
        entry_source
            .execution_mode()
            .instruction_width_bytes()
            .wrapping_mul(2),
    );
    let trusted_static_exit = GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit::new(static_exit_program_counter, entry_source.execution_mode())
        .with_successor_source(entry_source);
    Ok((Some(trusted_static_exit), executed_instruction_count))
}

impl Default for GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockPayload {
    fn default() -> Self {
        Self {
            entry_runs: [GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockEntryRunContract::default();
                GBA_ARM7TDMI_PREPARED_STATIC_BLOCK_MEMORY_EXECUTION_BLOCK_MAX_ENTRY_COUNT],
            entry_count: 0,
            execution_route: GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::default(),
        }
    }
}

impl GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockPayload {
    pub(in crate::gba_machine) const fn is_dummy(&self) -> bool {
        self.entry_count == 0
    }
}

impl GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockPayload {
    fn from_entry_source_after_entry_source_guard(
        machine: &GbaMachine,
        entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
        ignore_execution_diagnostics: bool,
    ) -> Option<Self> {
        let mut entry_runs = [GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockEntryRunContract::default();
            GBA_ARM7TDMI_PREPARED_STATIC_BLOCK_MEMORY_EXECUTION_BLOCK_MAX_ENTRY_COUNT];
        let mut entry_count = 0_u16;
        let mut next_entry_source = Some(entry_source);
        while usize::from(entry_count) < GBA_ARM7TDMI_PREPARED_STATIC_BLOCK_MEMORY_EXECUTION_BLOCK_MAX_ENTRY_COUNT {
            let Some(entry_source) = next_entry_source else {
                break;
            };
            let Some(entry_run) = GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockEntryRunContract::from_entry_source_after_entry_source_guard(
                machine,
                entry_source,
                ignore_execution_diagnostics,
            ) else {
                break;
            };
            entry_runs[usize::from(entry_count)] = entry_run;
            entry_count = entry_count.checked_add(1)?;

            let Some(trusted_static_exit) = entry_run.trusted_static_exit else {
                break;
            };
            let Some(successor_source) = trusted_static_exit.successor_source() else {
                break;
            };
            if successor_source.instruction_address() == entry_source.instruction_address()
                && successor_source.execution_mode() == entry_source.execution_mode()
                && successor_source.execution_block_handle() == entry_source.execution_block_handle()
            {
                break;
            }
            if machine.prepared_static_runtime_is_suppressed_for_execution_address(successor_source.instruction_address(), successor_source.execution_mode()) {
                break;
            }
            next_entry_source = Some(successor_source);
        }
        let execution_route = Self::execution_route_for_entries(&entry_runs, entry_count);
        (entry_count != 0).then_some(Self {
            entry_runs,
            entry_count,
            execution_route,
        })
    }

    fn entry_run(
        &self,
        entry_index: u16,
    ) -> Option<GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockEntryRunContract> {
        if entry_index >= self.entry_count {
            return None;
        }
        self.entry_runs.get(usize::from(entry_index)).copied()
    }

    fn thumb_single_register_copy_loop_run_parts(
        &self,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Option<GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterCopyLoopRunParts> {
        if self.entry_count != 1 || self.execution_route != GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::ThumbSingleRegisterCopyLoop {
            return None;
        }
        let entry_run = self.entry_runs.first()?;
        let entry_contract = entry_run.entry_contract(runtime_window_lease);
        let copy_run_contract = entry_run
            .thumb_single_register_block_copy_run_facts
            .with_entry_contract(entry_contract)?;
        Some(GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterCopyLoopRunParts {
            entry_source: entry_run.entry_source,
            entry_contract,
            copy_run_contract,
            trusted_static_exit: entry_run.trusted_static_exit,
            op_count: entry_run.op_count,
        })
    }

    fn thumb_store_multiple_loop_run_parts(
        &self,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Option<GbaMachineArm7tdmiPreparedStaticThumbStoreMultipleLoopRunParts> {
        if self.entry_count != 1 || self.execution_route != GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::ThumbStoreMultipleLoop {
            return None;
        }
        let entry_run = self.entry_runs.first()?;
        let entry_contract = entry_run.entry_contract(runtime_window_lease);
        let store_multiple_run_contract = entry_run
            .thumb_block_transfer_run_facts
            .with_thumb_store_multiple_entry_contract(entry_contract, entry_run.exit_contract)?;
        Some(GbaMachineArm7tdmiPreparedStaticThumbStoreMultipleLoopRunParts {
            entry_source: entry_run.entry_source,
            entry_contract,
            store_multiple_run_contract,
            trusted_static_exit: entry_run.trusted_static_exit,
            op_count: entry_run.op_count,
        })
    }

    fn execution_route_for_entries(
        entry_runs: &[GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockEntryRunContract],
        entry_count: u16,
    ) -> GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute {
        if entry_count == 0 {
            return GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::GenericEntries;
        }
        let mut entry_index = 0_u16;
        let mut can_use_thumb_load_multiple_direct_safe_chain = true;
        let mut can_use_thumb_single_register_copy_direct_safe_chain = true;
        let mut can_use_thumb_single_register_copy_loop = entry_count == 1;
        let mut can_use_thumb_store_multiple_direct_safe_chain = true;
        let mut can_use_thumb_store_multiple_loop = entry_count == 1;
        let mut all_entries_are_thumb_load_multiple = true;
        let mut all_entries_are_thumb_single_register_copy = true;
        let mut all_entries_are_thumb_store_multiple = true;
        while entry_index < entry_count {
            let Some(entry_run) = entry_runs.get(usize::from(entry_index)).copied() else {
                return GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::GenericEntries;
            };
            match entry_run.block_memory_backend_route {
                GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::ThumbLoadMultiple => {
                    all_entries_are_thumb_single_register_copy = false;
                    all_entries_are_thumb_store_multiple = false;
                    can_use_thumb_load_multiple_direct_safe_chain &=
                        thumb_load_multiple_direct_safe_chain_entry_is_packable(entry_run, entry_index.saturating_add(1) == entry_count);
                }
                GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::ThumbSingleRegisterCopy => {
                    all_entries_are_thumb_load_multiple = false;
                    all_entries_are_thumb_store_multiple = false;
                    can_use_thumb_single_register_copy_direct_safe_chain &= thumb_single_register_copy_direct_safe_chain_entry_is_packable(entry_run);
                    can_use_thumb_single_register_copy_loop &= thumb_single_register_copy_loop_entry_is_packable(entry_run);
                }
                GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::ThumbStoreMultiple => {
                    all_entries_are_thumb_load_multiple = false;
                    all_entries_are_thumb_single_register_copy = false;
                    can_use_thumb_store_multiple_direct_safe_chain &= thumb_store_multiple_direct_safe_chain_entry_is_packable(entry_run);
                    can_use_thumb_store_multiple_loop &= thumb_store_multiple_loop_entry_is_packable(entry_run);
                }
                _ => return GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::GenericEntries,
            }
            entry_index = entry_index.saturating_add(1);
        }
        if all_entries_are_thumb_load_multiple && can_use_thumb_load_multiple_direct_safe_chain {
            return GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::ThumbLoadMultipleDirectSafeChain;
        }
        if all_entries_are_thumb_single_register_copy && can_use_thumb_single_register_copy_direct_safe_chain {
            return GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::ThumbSingleRegisterCopyDirectSafeChain;
        }
        if all_entries_are_thumb_single_register_copy && can_use_thumb_single_register_copy_loop {
            return GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::ThumbSingleRegisterCopyLoop;
        }
        if all_entries_are_thumb_store_multiple && can_use_thumb_store_multiple_direct_safe_chain {
            return GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::ThumbStoreMultipleDirectSafeChain;
        }
        if all_entries_are_thumb_store_multiple && can_use_thumb_store_multiple_loop {
            return GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::ThumbStoreMultipleLoop;
        }
        if all_entries_are_thumb_store_multiple {
            return GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::ThumbStoreMultipleChain;
        }
        GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::GenericEntries
    }
}

impl GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRunContract {
    pub(super) fn from_payload_handle(
        machine: &GbaMachine,
        payload_handle: ArenaHandle,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Option<Self> {
        if !runtime_window_lease.has_cycle_budget() {
            return None;
        }
        let payload = machine.prepared_static_block_memory_execution_block_payload_ref_for_handle(payload_handle);
        if payload.is_dummy() {
            return None;
        }
        let thumb_single_register_copy_loop_run_parts = payload.thumb_single_register_copy_loop_run_parts(runtime_window_lease);
        let thumb_store_multiple_loop_run_parts = payload.thumb_store_multiple_loop_run_parts(runtime_window_lease);
        Some(Self {
            payload_handle,
            entry_count: payload.entry_count,
            execution_route: payload.execution_route,
            thumb_single_register_copy_loop_run_parts,
            thumb_store_multiple_loop_run_parts,
            runtime_window_lease,
        })
    }

    #[cfg(test)]
    pub(super) const fn has_cached_payload_handle(&self) -> bool {
        !self.payload_handle.is_dummy()
    }

    #[cfg(test)]
    pub(super) const fn has_uncached_inline_payload(&self) -> bool {
        false
    }

    fn entry_run(
        &self,
        machine: &GbaMachine,
        entry_index: u16,
    ) -> Option<GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockEntryRunContract> {
        machine
            .prepared_static_block_memory_execution_block_payload_ref_for_handle(self.payload_handle)
            .entry_run(entry_index)
    }

    const fn thumb_single_register_copy_loop_run_parts(&self) -> Option<GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterCopyLoopRunParts> {
        self.thumb_single_register_copy_loop_run_parts
    }

    const fn thumb_store_multiple_loop_run_parts(&self) -> Option<GbaMachineArm7tdmiPreparedStaticThumbStoreMultipleLoopRunParts> {
        self.thumb_store_multiple_loop_run_parts
    }

    const fn entry_count(&self) -> u16 {
        self.entry_count
    }

    fn execution_route(&self) -> GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute {
        self.execution_route
    }

    #[cfg(test)]
    pub(super) const fn uses_thumb_store_multiple_chain_route(&self) -> bool {
        matches!(
            self.execution_route,
            GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::ThumbStoreMultipleChain
                | GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::ThumbStoreMultipleDirectSafeChain
                | GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::ThumbStoreMultipleLoop
        )
    }

    #[cfg(test)]
    pub(super) const fn uses_thumb_store_multiple_direct_safe_chain_route(&self) -> bool {
        matches!(
            self.execution_route,
            GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::ThumbStoreMultipleDirectSafeChain
        )
    }

    #[cfg(test)]
    pub(super) const fn uses_thumb_store_multiple_loop_route(&self) -> bool {
        matches!(
            self.execution_route,
            GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::ThumbStoreMultipleLoop
        )
    }

    #[cfg(test)]
    pub(super) const fn has_cached_thumb_store_multiple_loop_run_parts(&self) -> bool {
        self.thumb_store_multiple_loop_run_parts.is_some()
    }

    #[cfg(test)]
    pub(super) const fn uses_thumb_load_multiple_direct_safe_chain_route(&self) -> bool {
        matches!(
            self.execution_route,
            GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::ThumbLoadMultipleDirectSafeChain
        )
    }

    #[cfg(test)]
    pub(super) const fn uses_thumb_single_register_copy_direct_safe_chain_route(&self) -> bool {
        matches!(
            self.execution_route,
            GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::ThumbSingleRegisterCopyDirectSafeChain
        )
    }

    #[cfg(test)]
    pub(super) const fn uses_thumb_single_register_copy_loop_route(&self) -> bool {
        matches!(
            self.execution_route,
            GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::ThumbSingleRegisterCopyLoop
        )
    }
}

impl GbaMachine {
    pub(in crate::gba_machine) fn reset_prepared_static_block_memory_execution_block_payloads(&mut self) {
        self.arm7tdmi_prepared_static_block_memory_execution_block_payload_arena
            .reset();
    }

    pub(in crate::gba_machine) fn prepared_static_block_memory_execution_block_payload_ref_for_handle(
        &self,
        payload_handle: ArenaHandle,
    ) -> &GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockPayload {
        self.arm7tdmi_prepared_static_block_memory_execution_block_payload_arena
            .get(payload_handle)
    }

    pub(in crate::gba_machine) fn record_prepared_static_block_memory_execution_block_payload_for_source(
        &mut self,
        entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    ) -> ArenaHandle {
        let Some(payload) =
            GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockPayload::from_entry_source_after_entry_source_guard(self, entry_source, true)
        else {
            return ArenaHandle::dummy();
        };
        if payload.is_dummy() {
            return ArenaHandle::dummy();
        }
        self.arm7tdmi_prepared_static_block_memory_execution_block_payload_arena
            .insert(payload)
    }

    pub(in crate::gba_machine) fn reserve_prepared_static_block_memory_execution_block_payload_capacity(
        &mut self,
        additional_payload_count: usize,
    ) {
        self.arm7tdmi_prepared_static_block_memory_execution_block_payload_arena
            .ensure_min_capacity(
                self.arm7tdmi_prepared_static_block_memory_execution_block_payload_arena
                    .len()
                    .saturating_add(additional_payload_count),
            );
    }
}

#[cfg(test)]
pub(super) fn execute_prepared_static_block_memory_execution_block_run_after_entry_source_guard(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    execute_prepared_static_block_memory_execution_block_run_with_entry_source_guard_trust(machine, run_contract, false)
}

pub(super) fn execute_prepared_static_block_memory_execution_block_run_after_trusted_entry_source_guard(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    execute_prepared_static_block_memory_execution_block_run_with_entry_source_guard_trust(machine, run_contract, true)
}

fn execute_prepared_static_block_memory_execution_block_run_with_entry_source_guard_trust(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRunContract,
    trust_current_execution_source: bool,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    match run_contract.execution_route() {
        GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::GenericEntries => {
            execute_prepared_static_block_memory_generic_entry_chain_after_entry_source_guard(machine, run_contract)
        }
        GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::ThumbLoadMultipleDirectSafeChain => {
            execute_prepared_static_thumb_load_multiple_direct_safe_chain_after_entry_source_guard(machine, run_contract)
        }
        GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::ThumbSingleRegisterCopyDirectSafeChain => {
            execute_prepared_static_thumb_single_register_copy_direct_safe_chain_after_entry_source_guard(machine, run_contract)
        }
        GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::ThumbSingleRegisterCopyLoop => {
            execute_prepared_static_thumb_single_register_copy_loop_after_entry_source_guard(machine, run_contract, trust_current_execution_source)
        }
        GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::ThumbStoreMultipleDirectSafeChain => {
            execute_prepared_static_thumb_store_multiple_direct_safe_chain_after_entry_source_guard(machine, run_contract)
        }
        GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::ThumbStoreMultipleLoop => {
            execute_prepared_static_thumb_store_multiple_loop_after_entry_source_guard(machine, run_contract, trust_current_execution_source)
        }
        GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRoute::ThumbStoreMultipleChain => {
            execute_prepared_static_thumb_store_multiple_chain_after_entry_source_guard(machine, run_contract)
        }
    }
}

fn execute_prepared_static_block_memory_generic_entry_chain_after_entry_source_guard(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    execute_prepared_static_block_memory_entry_chain_after_entry_source_guard(machine, run_contract, execute_prepared_static_block_memory_entry_run)
}

fn execute_prepared_static_thumb_store_multiple_chain_after_entry_source_guard(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    execute_prepared_static_block_memory_entry_chain_after_entry_source_guard(machine, run_contract, execute_prepared_static_thumb_store_multiple_entry_run)
}

fn execute_prepared_static_thumb_load_multiple_chain_after_entry_source_guard(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    execute_prepared_static_block_memory_entry_chain_after_entry_source_guard(machine, run_contract, execute_prepared_static_thumb_load_multiple_entry_run)
}

fn execute_prepared_static_thumb_store_multiple_direct_safe_chain_after_entry_source_guard(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    if let Some(packed_run_step) = try_execute_prepared_static_thumb_store_multiple_direct_safe_chain_after_entry_source_guard(machine, run_contract)? {
        return Ok(Some(packed_run_step));
    }
    execute_prepared_static_thumb_store_multiple_chain_after_entry_source_guard(machine, run_contract)
}

fn execute_prepared_static_thumb_store_multiple_loop_after_entry_source_guard(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRunContract,
    trust_current_execution_source: bool,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    let Some(run_parts) = run_contract.thumb_store_multiple_loop_run_parts() else {
        return Ok(None);
    };
    if !trust_current_execution_source && !run_parts.matches_current_execution_source(machine)? {
        return Ok(None);
    }
    let entry_contract = run_parts.entry_contract;
    if entry_contract.max_cycle_count() == 0 || entry_contract.op_count() == 0 {
        machine
            .arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_fallback_reason_with_class(
                GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::EmptyRun,
                GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory,
                entry_contract.instruction_address(),
            );
        return Ok(None);
    }
    if machine.dma_controller.pending_channel().is_some() {
        machine
            .arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_fallback_reason_with_class(
                GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::PendingDma,
                GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory,
                entry_contract.instruction_address(),
            );
        return Ok(None);
    }
    let prepared_run_attempt =
        machine.try_execute_prepared_static_thumb_store_multiple_run_contract_after_current_execution_guard(run_parts.store_multiple_run_contract)?;
    match prepared_run_attempt {
        crate::gba_machine::arm7tdmi_prepared_block_memory_backend::GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Executed(prepared_run_step) => {
            let (trusted_static_exit, member_op_count) = run_parts.trusted_static_exit_for_run(machine, &prepared_run_step)?;
            Ok(Some(complete_prepared_static_execution_block_single_entry_run(
                machine,
                entry_contract,
                prepared_run_step,
                trusted_static_exit,
                member_op_count,
            )?))
        }
        crate::gba_machine::arm7tdmi_prepared_block_memory_backend::GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Rejected(reason) => {
            machine
                .arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason_with_class(
                    reason,
                    GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory,
                    entry_contract.instruction_address(),
                );
            Ok(None)
        }
        crate::gba_machine::arm7tdmi_prepared_block_memory_backend::GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Declined => {
            machine
                .arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason_with_class(
                    GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::PreparedBackendDeclined,
                    GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory,
                    entry_contract.instruction_address(),
                );
            Ok(None)
        }
    }
}

fn execute_prepared_static_thumb_load_multiple_direct_safe_chain_after_entry_source_guard(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    if let Some(packed_run_step) = try_execute_prepared_static_thumb_load_multiple_direct_safe_chain_after_entry_source_guard(machine, run_contract)? {
        return Ok(Some(packed_run_step));
    }
    execute_prepared_static_thumb_load_multiple_chain_after_entry_source_guard(machine, run_contract)
}

fn execute_prepared_static_thumb_single_register_copy_direct_safe_chain_after_entry_source_guard(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    if let Some(packed_run_step) = try_execute_prepared_static_thumb_single_register_copy_direct_safe_chain_after_entry_source_guard(machine, run_contract)? {
        return Ok(Some(packed_run_step));
    }
    execute_prepared_static_block_memory_generic_entry_chain_after_entry_source_guard(machine, run_contract)
}

fn execute_prepared_static_thumb_single_register_copy_loop_after_entry_source_guard(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRunContract,
    trust_current_execution_source: bool,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    let Some(run_parts) = run_contract.thumb_single_register_copy_loop_run_parts() else {
        return Ok(None);
    };
    if !trust_current_execution_source && !run_parts.matches_current_execution_source(machine)? {
        return Ok(None);
    }
    let entry_contract = run_parts.entry_contract;
    if entry_contract.max_cycle_count() == 0 || entry_contract.op_count() == 0 {
        machine
            .arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_fallback_reason_with_class(
                GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::EmptyRun,
                GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory,
                entry_contract.instruction_address(),
            );
        return Ok(None);
    }
    if machine.dma_controller.pending_channel().is_some() {
        machine
            .arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_fallback_reason_with_class(
                GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::PendingDma,
                GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory,
                entry_contract.instruction_address(),
            );
        return Ok(None);
    }
    let prepared_run_attempt =
        machine.try_execute_prepared_static_thumb_single_register_block_copy_run_contract_after_current_execution_guard(run_parts.copy_run_contract)?;
    match prepared_run_attempt {
        crate::gba_machine::arm7tdmi_prepared_block_memory_backend::GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Executed(prepared_run_step) => {
            let (trusted_static_exit, member_op_count) = run_parts.trusted_static_exit_for_run(machine, &prepared_run_step)?;
            Ok(Some(complete_prepared_static_execution_block_single_entry_run(
                machine,
                entry_contract,
                prepared_run_step,
                trusted_static_exit,
                member_op_count,
            )?))
        }
        crate::gba_machine::arm7tdmi_prepared_block_memory_backend::GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Rejected(reason) => {
            machine
                .arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason_with_class(
                    reason,
                    GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory,
                    entry_contract.instruction_address(),
                );
            Ok(None)
        }
        crate::gba_machine::arm7tdmi_prepared_block_memory_backend::GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Declined => {
            machine
                .arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason_with_class(
                    GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::PreparedBackendDeclined,
                    GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory,
                    entry_contract.instruction_address(),
                );
            Ok(None)
        }
    }
}

fn execute_prepared_static_block_memory_entry_chain_after_entry_source_guard(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRunContract,
    execute_entry_run: fn(
        &mut GbaMachine,
        GbaMachineArm7tdmiPreparedStaticEntryContract,
        GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockEntryRunContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError>,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    let mut run_facts = GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts::default();
    let mut entry_index = 0_u16;
    while entry_index < run_contract.entry_count() {
        let Some(entry_run) = run_contract.entry_run(machine, entry_index) else {
            break;
        };
        if !entry_run.matches_current_execution_source(machine)? {
            if !run_facts.has_executed() {
                return Ok(None);
            }
            run_facts.record_explicit_trusted_successor_source(entry_run.entry_source);
            break;
        }
        let Some(remaining_cycle_budget) = run_facts.remaining_cycle_budget(run_contract.runtime_window_lease) else {
            if run_facts.has_executed() {
                run_facts.record_explicit_trusted_successor_source(entry_run.entry_source);
            }
            break;
        };
        if run_facts.has_executed()
            && prepared_static_min_cycle_budget_for_span_member_within_cycle_budget(machine, entry_run.span_member, remaining_cycle_budget).is_none()
        {
            run_facts.record_explicit_trusted_successor_source(entry_run.entry_source);
            break;
        }

        let entry_runtime_window_lease = run_contract
            .runtime_window_lease
            .with_cycle_budget(remaining_cycle_budget);
        let entry_contract = entry_run.entry_contract(entry_runtime_window_lease);
        let Some(prepared_run_step) = execute_entry_run(machine, entry_contract, entry_run)? else {
            if !run_facts.has_executed() {
                return Ok(None);
            }
            break;
        };
        let (trusted_static_exit, member_op_count) = entry_run.trusted_static_exit_for_run(machine, &prepared_run_step)?;
        if record_prepared_static_execution_block_entry_run_facts(
            machine,
            &mut run_facts,
            entry_contract,
            &prepared_run_step,
            trusted_static_exit,
            member_op_count,
        )? {
            break;
        }
        entry_index = entry_index
            .checked_add(1)
            .ok_or_else(|| DolrusError::new("gba machine prepared static BlockMemory execution-block entry index overflowed"))?;
    }
    if !run_facts.has_executed() {
        return Ok(None);
    }
    run_facts.record_performance_counters(machine);
    Ok(Some(run_facts.into_run_step()))
}

fn try_execute_prepared_static_thumb_store_multiple_direct_safe_chain_after_entry_source_guard(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    if machine.execution_diagnostics_enabled() {
        return Ok(None);
    }
    if !machine.arm7tdmi_instruction_runtime_state.is_idle() {
        machine.arm7tdmi_instruction_runtime_state.reset();
    }
    let mut fetch_kind = if machine.arm7tdmi_next_instruction_fetch_is_sequential {
        GbaMachineArm7tdmiFetchKind::Sequential
    } else {
        GbaMachineArm7tdmiFetchKind::NonSequential
    };
    let Some(first_entry_run) = run_contract.entry_run(machine, 0) else {
        return Ok(None);
    };
    if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || machine.arm7tdmi_sequential_fetch_queue.is_empty() {
        machine
            .arm7tdmi_sequential_fetch_queue
            .prime_prefetched_future_window(
                &mut machine.memory_map,
                first_entry_run.span_member.execution_mode(),
                first_entry_run.span_member.instruction_address(),
            );
    }
    machine.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
    let timing_surface = machine.arm7tdmi_timing_surface;
    let mut game_pak_prefetch_state = machine.arm7tdmi_game_pak_prefetch_state;
    let mut working_register_file = machine.arm7tdmi_register_file.clone();
    let mut run_facts = GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts::default();
    let mut entry_index = 0_u16;
    let mut executed_instruction_count = 0_u32;
    let mut executed_store_byte_count = 0_u64;
    let mut last_instruction_address = None;

    while entry_index < run_contract.entry_count() {
        let Some(entry_run) = run_contract.entry_run(machine, entry_index) else {
            break;
        };
        if !entry_run.matches_register_file_execution_source(&working_register_file)? {
            if !run_facts.has_executed() {
                return Ok(None);
            }
            run_facts.record_explicit_trusted_successor_source(entry_run.entry_source);
            break;
        }
        let Some(remaining_cycle_budget) = run_facts.remaining_cycle_budget(run_contract.runtime_window_lease) else {
            run_facts.record_explicit_trusted_successor_source(entry_run.entry_source);
            break;
        };
        let entry_runtime_window_lease = run_contract
            .runtime_window_lease
            .with_cycle_budget(remaining_cycle_budget);
        let entry_contract = entry_run.entry_contract(entry_runtime_window_lease);

        let block_transfer_facts = entry_run.thumb_block_transfer_run_facts;
        if !block_transfer_facts.is_valid() {
            if !run_facts.has_executed() {
                return Ok(None);
            }
            run_facts.record_explicit_trusted_successor_source(entry_run.entry_source);
            break;
        }
        let destination_base_register_index = block_transfer_facts.base_register_index();
        let transfer_word_count = block_transfer_facts.transfer_word_count();
        let transfer_byte_count = block_transfer_facts.transfer_byte_count();
        let register_walk_plan = Arm7tdmiThumbBlockDataTransferRegisterWalkPlan::new(block_transfer_facts.data_register_mask());
        let base_address = working_register_file.read_register(usize::from(destination_base_register_index))?;
        let Some(start_address) = direct_safe_arm_block_transfer_start_address(
            base_address,
            transfer_byte_count,
            block_transfer_facts.block_transfer_increments_address(),
            block_transfer_facts.block_transfer_pre_indexes(),
        ) else {
            break;
        };
        let aligned_start_address = Arm7tdmiMemoryAccessWidth::Word.aligned_address(start_address);
        let mut store_surfaces = empty_direct_safe_thumb_block_transfer_store_surfaces();
        let mut surfaces_are_direct_safe = true;
        for transfer_index in 0..transfer_word_count {
            let Some(transfer_address) = checked_thumb_block_transfer_word_address(aligned_start_address, transfer_index) else {
                surfaces_are_direct_safe = false;
                break;
            };
            let Some(store_surface) = machine
                .memory_map
                .direct_safe_word_store_surface(transfer_address)
            else {
                surfaces_are_direct_safe = false;
                break;
            };
            store_surfaces[usize::from(transfer_index)] = Some(store_surface);
        }
        if !surfaces_are_direct_safe {
            if !run_facts.has_executed() {
                return Ok(None);
            }
            run_facts.record_explicit_trusted_successor_source(entry_run.entry_source);
            break;
        }

        let instruction_fetch_timing_plan = entry_contract.instruction_fetch_timing_plan_for_op_index(0)?;
        let timing_outcome = direct_safe_store_block_transfer_materialized_instruction_timing_outcome(
            fetch_kind,
            entry_contract.instruction_address(),
            instruction_fetch_timing_plan,
            instruction_fetch_timing_plan.access_width(),
            aligned_start_address,
            transfer_word_count,
            game_pak_prefetch_state,
            timing_surface,
        )?;
        let instruction_cycle_count = timing_outcome.total_cycle_count();
        if instruction_cycle_count == 0 {
            return Err(DolrusError::new(
                "gba machine ARM7TDMI timing recorded a zero-cycle prepared Thumb store-multiple direct-safe chain instruction",
            ));
        }
        if instruction_cycle_count > remaining_cycle_budget {
            if !run_facts.has_executed() {
                return Ok(None);
            }
            run_facts.record_explicit_trusted_successor_source(entry_run.entry_source);
            break;
        }

        for transfer_index in 0..transfer_word_count {
            let transfer_address = trusted_thumb_block_transfer_word_address(aligned_start_address, transfer_index);
            let register_index = register_walk_plan.register_index_at(transfer_index);
            let stored_value = working_register_file.read_register(register_index)?;
            let store_surface = store_surfaces[usize::from(transfer_index)]
                .ok_or_else(|| DolrusError::new("gba machine prepared Thumb store-multiple direct-safe chain store surface was missing"))?;
            machine.invalidate_arm7tdmi_decode_cache_for_work_ram_write(transfer_address, Arm7tdmiMemoryAccessWidth::Word);
            machine
                .memory_map
                .store_direct_safe_word(store_surface, stored_value)?;
        }
        let base_writeback_value =
            direct_safe_arm_block_transfer_writeback_value(base_address, transfer_byte_count, block_transfer_facts.block_transfer_increments_address());
        working_register_file.write_register(usize::from(destination_base_register_index), base_writeback_value)?;
        advance_program_counter_for_sequential_execution(&mut working_register_file, entry_contract.execution_mode())?;

        let prepared_run_step = GbaMachineArm7tdmiActiveBlockTailRunStep::new(instruction_cycle_count, 1, None);
        let should_stop = record_prepared_static_execution_block_entry_run_facts(
            machine,
            &mut run_facts,
            entry_contract,
            &prepared_run_step,
            entry_run.trusted_static_exit,
            entry_run.entry_source.op_count(),
        )?;
        executed_instruction_count = executed_instruction_count.saturating_add(1);
        executed_store_byte_count = executed_store_byte_count.saturating_add(u64::from(transfer_byte_count));
        game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        last_instruction_address = Some(entry_contract.instruction_address());
        fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;
        entry_index = entry_index.saturating_add(1);
        if should_stop {
            break;
        }
    }

    if !run_facts.has_executed() {
        return Ok(None);
    }
    machine.arm7tdmi_register_file = working_register_file;
    machine.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
    machine.arm7tdmi_next_instruction_fetch_is_sequential = true;
    let last_instruction_address = last_instruction_address
        .ok_or_else(|| DolrusError::new("gba machine prepared Thumb store-multiple direct-safe chain completed without an instruction address"))?;
    machine
        .arm7tdmi_sequential_fetch_queue
        .prime_prefetched_future_window(&mut machine.memory_map, ArmExecutionMode::Thumb, last_instruction_address);
    machine
        .arm7tdmi_performance_counters
        .record_prepared_effect_block_entry_execution_with_class(executed_instruction_count, GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory);
    machine
        .arm7tdmi_performance_counters
        .record_prepared_effect_block_payload_block_transfer_execution(executed_store_byte_count);
    run_facts.record_performance_counters(machine);
    Ok(Some(run_facts.into_run_step()))
}

fn try_execute_prepared_static_thumb_load_multiple_direct_safe_chain_after_entry_source_guard(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    if machine.execution_diagnostics_enabled() {
        return Ok(None);
    }
    if !machine.arm7tdmi_instruction_runtime_state.is_idle() {
        machine.arm7tdmi_instruction_runtime_state.reset();
    }
    let mut fetch_kind = if machine.arm7tdmi_next_instruction_fetch_is_sequential {
        GbaMachineArm7tdmiFetchKind::Sequential
    } else {
        GbaMachineArm7tdmiFetchKind::NonSequential
    };
    let Some(first_entry_run) = run_contract.entry_run(machine, 0) else {
        return Ok(None);
    };
    if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || machine.arm7tdmi_sequential_fetch_queue.is_empty() {
        machine
            .arm7tdmi_sequential_fetch_queue
            .prime_prefetched_future_window(
                &mut machine.memory_map,
                first_entry_run.span_member.execution_mode(),
                first_entry_run.span_member.instruction_address(),
            );
    }
    machine.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
    let timing_surface = machine.arm7tdmi_timing_surface;
    let mut game_pak_prefetch_state = machine.arm7tdmi_game_pak_prefetch_state;
    let mut working_register_file = machine.arm7tdmi_register_file.clone();
    let mut run_facts = GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts::default();
    let mut entry_index = 0_u16;
    let mut executed_instruction_count = 0_u32;
    let mut executed_load_byte_count = 0_u64;
    let mut last_instruction_address = None;
    let mut completed_with_program_counter_load = false;

    while entry_index < run_contract.entry_count() {
        let Some(entry_run) = run_contract.entry_run(machine, entry_index) else {
            break;
        };
        if !entry_run.matches_register_file_execution_source(&working_register_file)? {
            if !run_facts.has_executed() {
                return Ok(None);
            }
            run_facts.record_explicit_trusted_successor_source(entry_run.entry_source);
            break;
        }
        let Some(remaining_cycle_budget) = run_facts.remaining_cycle_budget(run_contract.runtime_window_lease) else {
            run_facts.record_explicit_trusted_successor_source(entry_run.entry_source);
            break;
        };
        let entry_runtime_window_lease = run_contract
            .runtime_window_lease
            .with_cycle_budget(remaining_cycle_budget);
        let entry_contract = entry_run.entry_contract(entry_runtime_window_lease);

        let block_transfer_facts = entry_run.thumb_block_transfer_run_facts;
        if !block_transfer_facts.is_valid() {
            if !run_facts.has_executed() {
                return Ok(None);
            }
            run_facts.record_explicit_trusted_successor_source(entry_run.entry_source);
            break;
        }
        let source_base_register_index = block_transfer_facts.base_register_index();
        let loads_program_counter = block_transfer_facts.loads_program_counter();
        let transfer_word_count = block_transfer_facts.transfer_word_count();
        let transfer_byte_count = block_transfer_facts.transfer_byte_count();
        let register_walk_plan = Arm7tdmiThumbBlockDataTransferRegisterWalkPlan::new(block_transfer_facts.data_register_mask());
        let base_address = working_register_file.read_register(usize::from(source_base_register_index))?;
        let Some(start_address) = direct_safe_arm_block_transfer_start_address(
            base_address,
            transfer_byte_count,
            block_transfer_facts.block_transfer_increments_address(),
            block_transfer_facts.block_transfer_pre_indexes(),
        ) else {
            break;
        };
        let aligned_start_address = Arm7tdmiMemoryAccessWidth::Word.aligned_address(start_address);
        let mut load_proofs = empty_direct_safe_thumb_block_transfer_load_proofs();
        let mut loads_are_direct_safe = true;
        for transfer_index in 0..transfer_word_count {
            let Some(transfer_address) = checked_thumb_block_transfer_word_address(aligned_start_address, transfer_index) else {
                loads_are_direct_safe = false;
                break;
            };
            let Some(load_proof) = machine.prove_direct_safe_load_region(transfer_address, Arm7tdmiMemoryAccessWidth::Word)? else {
                loads_are_direct_safe = false;
                break;
            };
            load_proofs[usize::from(transfer_index)] = Some(load_proof);
        }
        if !loads_are_direct_safe {
            if !run_facts.has_executed() {
                return Ok(None);
            }
            run_facts.record_explicit_trusted_successor_source(entry_run.entry_source);
            break;
        }

        let instruction_fetch_timing_plan = entry_contract.instruction_fetch_timing_plan_for_op_index(0)?;
        let timing_outcome = if loads_program_counter {
            let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new_with_timing_surface(
                fetch_kind,
                entry_contract.instruction_address(),
                entry_contract.execution_mode(),
                instruction_fetch_timing_plan.access_width(),
                instruction_fetch_timing_plan.access_region(),
                game_pak_prefetch_state,
                timing_surface,
            );
            cycle_counter.record_current_instruction_fetch_with_current_timing_surface()?;
            cycle_counter.buffer_block_transfer_prefetch_overlap();
            for transfer_index in 0..transfer_word_count {
                let transfer_address = trusted_thumb_block_transfer_word_address(aligned_start_address, transfer_index);
                cycle_counter.record_data_load_with_current_timing_surface(transfer_address, Arm7tdmiMemoryAccessWidth::Word)?;
            }
            cycle_counter.record_block_data_transfer_timing_correction_with_current_timing_surface(true, transfer_word_count)?;
            cycle_counter.record_data_access_fetch_penalty_with_current_timing_surface()?;
            let target_instruction_address = machine.memory_map.load_direct_safe_word(
                load_proofs[usize::from(transfer_word_count.saturating_sub(1))]
                    .ok_or_else(|| DolrusError::new("gba machine prepared Thumb load-multiple direct-safe chain PC proof was missing during timing"))?
                    .load_surface(),
            )? & THUMB_BLOCK_DATA_TRANSFER_TARGET_MASK;
            cycle_counter.record_control_transfer_pipeline_refill_with_current_timing_surface(target_instruction_address, ArmExecutionMode::Thumb)?;
            cycle_counter.finish()
        } else {
            direct_safe_load_block_transfer_materialized_instruction_timing_outcome(
                fetch_kind,
                entry_contract.instruction_address(),
                instruction_fetch_timing_plan,
                instruction_fetch_timing_plan.access_width(),
                aligned_start_address,
                transfer_word_count,
                game_pak_prefetch_state,
                timing_surface,
            )?
        };
        let instruction_cycle_count = timing_outcome.total_cycle_count();
        if instruction_cycle_count == 0 {
            return Err(DolrusError::new(
                "gba machine ARM7TDMI timing recorded a zero-cycle prepared Thumb load-multiple direct-safe chain instruction",
            ));
        }
        if instruction_cycle_count > remaining_cycle_budget {
            if !run_facts.has_executed() {
                return Ok(None);
            }
            run_facts.record_explicit_trusted_successor_source(entry_run.entry_source);
            break;
        }

        for transfer_index in 0..transfer_word_count {
            let load_proof = load_proofs[usize::from(transfer_index)]
                .ok_or_else(|| DolrusError::new("gba machine prepared Thumb load-multiple direct-safe chain proof was missing"))?;
            let loaded_value = machine
                .memory_map
                .load_direct_safe_word(load_proof.load_surface())?;
            let register_index = register_walk_plan.register_index_at(transfer_index);
            working_register_file.write_register(register_index, loaded_value)?;
        }
        if block_transfer_facts.block_transfer_writes_back() {
            let base_writeback_value =
                direct_safe_arm_block_transfer_writeback_value(base_address, transfer_byte_count, block_transfer_facts.block_transfer_increments_address());
            working_register_file.write_register(usize::from(source_base_register_index), base_writeback_value)?;
        }
        if loads_program_counter {
            let target_instruction_address = working_register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)? & THUMB_BLOCK_DATA_TRANSFER_TARGET_MASK;
            prepare_program_counter_for_control_transfer(&mut working_register_file, target_instruction_address, ArmExecutionMode::Thumb)?;
        } else {
            advance_program_counter_for_sequential_execution(&mut working_register_file, entry_contract.execution_mode())?;
        }

        let prepared_run_step = GbaMachineArm7tdmiActiveBlockTailRunStep::new(instruction_cycle_count, 1, None);
        let should_stop = record_prepared_static_execution_block_entry_run_facts(
            machine,
            &mut run_facts,
            entry_contract,
            &prepared_run_step,
            entry_run.trusted_static_exit,
            entry_run.entry_source.op_count(),
        )?;
        executed_instruction_count = executed_instruction_count.saturating_add(1);
        executed_load_byte_count = executed_load_byte_count.saturating_add(u64::from(transfer_byte_count));
        game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        last_instruction_address = Some(entry_contract.instruction_address());
        fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;
        entry_index = entry_index.saturating_add(1);
        if loads_program_counter {
            completed_with_program_counter_load = true;
            break;
        }
        if should_stop {
            break;
        }
    }

    if !run_facts.has_executed() {
        return Ok(None);
    }
    machine.arm7tdmi_register_file = working_register_file;
    machine.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
    machine.arm7tdmi_next_instruction_fetch_is_sequential = true;
    let last_instruction_address = last_instruction_address
        .ok_or_else(|| DolrusError::new("gba machine prepared Thumb load-multiple direct-safe chain completed without an instruction address"))?;
    if completed_with_program_counter_load {
        machine.clear_active_arm7tdmi_block_cursor();
        machine.latch_external_bios_prefetch_after_bios_control_transfer(last_instruction_address)?;
        machine.arm7tdmi_sequential_fetch_queue.clear();
    } else {
        machine
            .arm7tdmi_sequential_fetch_queue
            .prime_prefetched_future_window(&mut machine.memory_map, ArmExecutionMode::Thumb, last_instruction_address);
    }
    machine
        .arm7tdmi_performance_counters
        .record_prepared_effect_block_entry_execution_with_class(executed_instruction_count, GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory);
    machine
        .arm7tdmi_performance_counters
        .record_prepared_effect_block_payload_block_transfer_execution(executed_load_byte_count);
    run_facts.record_performance_counters(machine);
    Ok(Some(run_facts.into_run_step()))
}

fn try_execute_prepared_static_thumb_single_register_copy_direct_safe_chain_after_entry_source_guard(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    if machine.execution_diagnostics_enabled() {
        return Ok(None);
    }
    if !machine.arm7tdmi_instruction_runtime_state.is_idle() {
        machine.arm7tdmi_instruction_runtime_state.reset();
    }
    let mut first_load_fetch_kind = if machine.arm7tdmi_next_instruction_fetch_is_sequential {
        GbaMachineArm7tdmiFetchKind::Sequential
    } else {
        GbaMachineArm7tdmiFetchKind::NonSequential
    };
    let Some(first_entry_run) = run_contract.entry_run(machine, 0) else {
        return Ok(None);
    };
    if first_load_fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || machine.arm7tdmi_sequential_fetch_queue.is_empty() {
        machine
            .arm7tdmi_sequential_fetch_queue
            .prime_prefetched_future_window(
                &mut machine.memory_map,
                first_entry_run.span_member.execution_mode(),
                first_entry_run.span_member.instruction_address(),
            );
    }
    machine.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
    let timing_surface = machine.arm7tdmi_timing_surface;
    let mut game_pak_prefetch_state = machine.arm7tdmi_game_pak_prefetch_state;
    let mut run_facts = GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts::default();
    let mut entry_index = 0_u16;
    let mut executed_instruction_count = 0_u32;
    let mut executed_copy_byte_count = 0_u64;
    let mut last_instruction_address = None;

    while entry_index < run_contract.entry_count() {
        let Some(entry_run) = run_contract.entry_run(machine, entry_index) else {
            break;
        };
        if !entry_run.matches_register_file_execution_source(&machine.arm7tdmi_register_file)? {
            if !run_facts.has_executed() {
                return Ok(None);
            }
            run_facts.record_explicit_trusted_successor_source(entry_run.entry_source);
            break;
        }
        let Some(remaining_cycle_budget) = run_facts.remaining_cycle_budget(run_contract.runtime_window_lease) else {
            run_facts.record_explicit_trusted_successor_source(entry_run.entry_source);
            break;
        };
        let entry_runtime_window_lease = run_contract
            .runtime_window_lease
            .with_cycle_budget(remaining_cycle_budget);
        let entry_contract = entry_run.entry_contract(entry_runtime_window_lease);
        #[cfg(any(test, debug_assertions))]
        {
            if !thumb_single_register_copy_direct_safe_chain_entry_opcodes_match(machine, entry_contract, entry_run)? {
                if !run_facts.has_executed() {
                    return Ok(None);
                }
                run_facts.record_explicit_trusted_successor_source(entry_run.entry_source);
                break;
            }
        }

        let copy_run_facts = entry_run.thumb_single_register_block_copy_run_facts;
        if !copy_run_facts.is_valid() {
            if !run_facts.has_executed() {
                return Ok(None);
            }
            run_facts.record_explicit_trusted_successor_source(entry_run.entry_source);
            break;
        }
        let source_base_register_index = copy_run_facts.source_base_register_index();
        let destination_base_register_index = copy_run_facts.destination_base_register_index();
        let data_register_index = copy_run_facts.data_register_index();

        let source_address = machine
            .arm7tdmi_register_file
            .read_register(usize::from(source_base_register_index))?;
        let destination_address = machine
            .arm7tdmi_register_file
            .read_register(usize::from(destination_base_register_index))?;
        if source_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(source_address)
            || destination_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(destination_address)
        {
            if !run_facts.has_executed() {
                return Ok(None);
            }
            run_facts.record_explicit_trusted_successor_source(entry_run.entry_source);
            break;
        }

        let Some(load_proof) = machine.prove_direct_safe_load_region(source_address, Arm7tdmiMemoryAccessWidth::Word)? else {
            if !run_facts.has_executed() {
                return Ok(None);
            }
            run_facts.record_explicit_trusted_successor_source(entry_run.entry_source);
            break;
        };
        let Some(store_surface) = machine
            .memory_map
            .direct_safe_word_store_surface(destination_address)
        else {
            if !run_facts.has_executed() {
                return Ok(None);
            }
            run_facts.record_explicit_trusted_successor_source(entry_run.entry_source);
            break;
        };

        let load_instruction_address = entry_contract.instruction_address_for_op_index(0)?;
        let load_timing_plan = entry_contract.instruction_fetch_timing_plan_for_op_index(0)?;
        let load_timing_outcome = direct_safe_load_single_word_block_transfer_materialized_instruction_timing_outcome(
            first_load_fetch_kind,
            load_instruction_address,
            load_timing_plan,
            load_timing_plan.access_width(),
            source_address,
            game_pak_prefetch_state,
            timing_surface,
        )?;
        let load_cycle_count = load_timing_outcome.total_cycle_count();
        if load_cycle_count == 0 {
            return Err(DolrusError::new(
                "gba machine ARM7TDMI timing recorded a zero-cycle prepared Thumb copy-pair direct-safe chain load",
            ));
        }
        let cycle_count_after_load = load_cycle_count;

        let store_instruction_address = entry_contract.instruction_address_for_op_index(1)?;
        let store_timing_plan = entry_contract.instruction_fetch_timing_plan_for_op_index(1)?;
        let store_timing_outcome = direct_safe_store_single_word_block_transfer_materialized_instruction_timing_outcome(
            GbaMachineArm7tdmiFetchKind::Sequential,
            store_instruction_address,
            store_timing_plan,
            store_timing_plan.access_width(),
            destination_address,
            load_timing_outcome.game_pak_prefetch_state(),
            timing_surface,
        )?;
        let store_cycle_count = store_timing_outcome.total_cycle_count();
        if store_cycle_count == 0 {
            return Err(DolrusError::new(
                "gba machine ARM7TDMI timing recorded a zero-cycle prepared Thumb copy-pair direct-safe chain store",
            ));
        }
        let entry_cycle_count = cycle_count_after_load
            .checked_add(store_cycle_count)
            .ok_or_else(|| DolrusError::new("gba machine prepared Thumb copy-pair direct-safe chain cycle count overflowed"))?;
        if entry_cycle_count > remaining_cycle_budget {
            if !run_facts.has_executed() {
                return Ok(None);
            }
            run_facts.record_explicit_trusted_successor_source(entry_run.entry_source);
            break;
        }

        let loaded_value = machine
            .memory_map
            .load_direct_safe_word(load_proof.load_surface())?;
        machine
            .arm7tdmi_register_file
            .write_register(usize::from(data_register_index), loaded_value)?;
        let next_source_address = source_address.wrapping_add(Arm7tdmiMemoryAccessWidth::Word.byte_count());
        machine
            .arm7tdmi_register_file
            .write_register(usize::from(source_base_register_index), next_source_address)?;
        advance_program_counter_for_sequential_execution(&mut machine.arm7tdmi_register_file, entry_contract.execution_mode())?;

        machine.invalidate_arm7tdmi_decode_cache_for_work_ram_write(destination_address, Arm7tdmiMemoryAccessWidth::Word);
        machine
            .memory_map
            .store_direct_safe_word(store_surface, loaded_value)?;
        let next_destination_address = destination_address.wrapping_add(Arm7tdmiMemoryAccessWidth::Word.byte_count());
        machine
            .arm7tdmi_register_file
            .write_register(usize::from(destination_base_register_index), next_destination_address)?;
        advance_program_counter_for_sequential_execution(&mut machine.arm7tdmi_register_file, entry_contract.execution_mode())?;

        let prepared_run_step = GbaMachineArm7tdmiActiveBlockTailRunStep::new(entry_cycle_count, 2, None);
        let should_stop = record_prepared_static_execution_block_entry_run_facts(
            machine,
            &mut run_facts,
            entry_contract,
            &prepared_run_step,
            entry_run.trusted_static_exit,
            entry_run.entry_source.op_count(),
        )?;
        executed_instruction_count = executed_instruction_count.saturating_add(2);
        executed_copy_byte_count = executed_copy_byte_count.saturating_add(u64::from(Arm7tdmiMemoryAccessWidth::Word.byte_count()));
        game_pak_prefetch_state = store_timing_outcome.game_pak_prefetch_state();
        last_instruction_address = Some(store_instruction_address);
        first_load_fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;
        entry_index = entry_index.saturating_add(1);
        if should_stop {
            break;
        }
    }

    if !run_facts.has_executed() {
        return Ok(None);
    }
    machine.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
    machine.arm7tdmi_next_instruction_fetch_is_sequential = true;
    let last_instruction_address = last_instruction_address
        .ok_or_else(|| DolrusError::new("gba machine prepared Thumb copy-pair direct-safe chain completed without an instruction address"))?;
    machine
        .arm7tdmi_sequential_fetch_queue
        .prime_prefetched_future_window(&mut machine.memory_map, ArmExecutionMode::Thumb, last_instruction_address);
    machine
        .arm7tdmi_performance_counters
        .record_prepared_effect_block_entry_execution_with_class(executed_instruction_count, GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory);
    machine
        .arm7tdmi_performance_counters
        .record_prepared_effect_block_payload_copy_execution(executed_copy_byte_count);
    run_facts.record_performance_counters(machine);
    Ok(Some(run_facts.into_run_step()))
}

#[cfg(any(test, debug_assertions))]
fn thumb_single_register_copy_direct_safe_chain_entry_opcodes_match(
    machine: &GbaMachine,
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    entry_run: GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockEntryRunContract,
) -> Result<bool, DolrusError> {
    let copy_run_facts = entry_run.thumb_single_register_block_copy_run_facts;
    if !copy_run_facts.is_valid() {
        return Ok(false);
    }
    let source_base_register_index = copy_run_facts.source_base_register_index();
    let destination_base_register_index = copy_run_facts.destination_base_register_index();
    let data_register_index = copy_run_facts.data_register_index();

    let load_instruction_address = entry_contract.instruction_address_for_op_index(0)?;
    let Some(load_opcode_bits) = machine
        .memory_map
        .load_common_visible_rom_opcode_bits(load_instruction_address, Arm7tdmiMemoryAccessWidth::Halfword)
        .ok()
        .map(|opcode_bits| opcode_bits as u16)
    else {
        return Ok(false);
    };
    let Some((load_base_register_index, load_data_register_index)) =
        thumb_single_register_block_transfer_shape(load_opcode_bits, THUMB_LOAD_MULTIPLE_OPCODE_BITS)
    else {
        return Ok(false);
    };
    let store_instruction_address = entry_contract.instruction_address_for_op_index(1)?;
    let Some(store_opcode_bits) = machine
        .memory_map
        .load_common_visible_rom_opcode_bits(store_instruction_address, Arm7tdmiMemoryAccessWidth::Halfword)
        .ok()
        .map(|opcode_bits| opcode_bits as u16)
    else {
        return Ok(false);
    };
    let Some((store_base_register_index, store_data_register_index)) =
        thumb_single_register_block_transfer_shape(store_opcode_bits, THUMB_STORE_MULTIPLE_OPCODE_BITS)
    else {
        return Ok(false);
    };
    Ok(load_base_register_index == source_base_register_index
        && store_base_register_index == destination_base_register_index
        && load_data_register_index == data_register_index
        && store_data_register_index == data_register_index)
}

#[cfg(any(test, debug_assertions))]
fn thumb_single_register_block_transfer_shape(
    opcode_bits: u16,
    expected_opcode_bits: u16,
) -> Option<(u8, u8)> {
    if opcode_bits & THUMB_BLOCK_TRANSFER_OPCODE_MASK != expected_opcode_bits {
        return None;
    }
    let register_mask = opcode_bits & 0x00FF;
    if register_mask.count_ones() != 1 {
        return None;
    }
    let base_register_index = ((opcode_bits >> 8) & 0x7) as u8;
    let data_register_index = register_mask.trailing_zeros() as u8;
    if base_register_index == data_register_index {
        return None;
    }
    Some((base_register_index, data_register_index))
}

fn thumb_single_register_copy_direct_safe_chain_entry_is_packable(
    entry_run: GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockEntryRunContract
) -> bool {
    if entry_run.span_member.execution_mode() != ArmExecutionMode::Thumb || entry_run.span_member.op_count() != 2 {
        return false;
    }
    let copy_run_facts = entry_run.thumb_single_register_block_copy_run_facts;
    copy_run_facts.is_valid() && copy_run_facts.transfer_word_count() == 1 && copy_run_facts.pair_op_count() == 2
}

fn thumb_single_register_copy_loop_entry_is_packable(entry_run: GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockEntryRunContract) -> bool {
    if entry_run.span_member.execution_mode() != ArmExecutionMode::Thumb || entry_run.span_member.op_count() < 4 {
        return false;
    }
    entry_run
        .thumb_single_register_block_copy_run_facts
        .is_copy_loop()
}

fn thumb_load_multiple_direct_safe_chain_entry_is_packable(
    entry_run: GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockEntryRunContract,
    is_terminal_entry: bool,
) -> bool {
    if entry_run.span_member.execution_mode() != ArmExecutionMode::Thumb || entry_run.span_member.op_count() != 1 {
        return false;
    }
    let block_transfer_facts = entry_run.thumb_block_transfer_run_facts;
    if !block_transfer_facts.is_valid()
        || !block_transfer_facts.is_read_only()
        || !block_transfer_facts.block_transfer_increments_address()
        || block_transfer_facts.block_transfer_pre_indexes()
    {
        return false;
    }
    let base_register_index = block_transfer_facts.base_register_index();
    let loads_program_counter = block_transfer_facts.loads_program_counter();
    let data_register_mask = block_transfer_facts.data_register_mask();
    let is_load_multiple = !loads_program_counter && base_register_index <= 7 && data_register_mask & !0x00FF == 0;
    let is_pop =
        base_register_index == ARM_STACK_POINTER_REGISTER_INDEX as u8 && data_register_mask & !((1u16 << ARM_PROGRAM_COUNTER_REGISTER_INDEX) | 0x00FF) == 0;
    if (!is_load_multiple && !is_pop) || (loads_program_counter && !is_terminal_entry) {
        return false;
    }
    !block_transfer_facts.block_transfer_writes_back() || data_register_mask & (1u16 << base_register_index) == 0
}

fn thumb_store_multiple_direct_safe_chain_entry_is_packable(entry_run: GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockEntryRunContract) -> bool {
    if entry_run.span_member.execution_mode() != ArmExecutionMode::Thumb || entry_run.span_member.op_count() != 1 {
        return false;
    }
    let block_transfer_facts = entry_run.thumb_block_transfer_run_facts;
    if !block_transfer_facts.is_valid() || !block_transfer_facts.is_write_only() || !block_transfer_facts.block_transfer_writes_back() {
        return false;
    }
    let base_register_index = block_transfer_facts.base_register_index();
    let data_register_mask = block_transfer_facts.data_register_mask();
    let is_store_multiple = base_register_index <= 7
        && block_transfer_facts.block_transfer_increments_address()
        && !block_transfer_facts.block_transfer_pre_indexes()
        && data_register_mask & !0x00FF == 0;
    let is_push = base_register_index == ARM_STACK_POINTER_REGISTER_INDEX as u8
        && !block_transfer_facts.block_transfer_increments_address()
        && block_transfer_facts.block_transfer_pre_indexes()
        && data_register_mask & !((1u16 << 14) | 0x00FF) == 0;
    is_store_multiple || is_push
}

fn thumb_store_multiple_loop_entry_is_packable(entry_run: GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockEntryRunContract) -> bool {
    if entry_run.span_member.execution_mode() != ArmExecutionMode::Thumb || entry_run.span_member.op_count() != 2 {
        return false;
    }
    let block_transfer_facts = entry_run.thumb_block_transfer_run_facts;
    if !block_transfer_facts.is_valid()
        || !block_transfer_facts.is_write_only()
        || !block_transfer_facts.block_transfer_writes_back()
        || !block_transfer_facts.block_transfer_increments_address()
        || block_transfer_facts.block_transfer_pre_indexes()
        || block_transfer_facts.data_register_mask() & !0x00FF != 0
        || !entry_run.exit_contract.has_dynamic_exit()
    {
        return false;
    }
    block_transfer_facts.base_register_index() <= 7
}

fn execute_prepared_static_block_memory_entry_run(
    machine: &mut GbaMachine,
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    entry_run: GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockEntryRunContract,
) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
    if entry_run.block_memory_backend_route == GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::ArmBlockTransfer {
        if let Some(arm_block_transfer_run_contract) = entry_run
            .arm_block_transfer_run_facts
            .with_entry_contract(entry_contract)
        {
            if let Some(prepared_run_step) = machine.try_execute_prepared_static_arm_block_transfer_run_contract(arm_block_transfer_run_contract)? {
                return Ok(Some(prepared_run_step));
            }
        }
    }
    machine.execute_prepared_static_block_memory_entry_run(
        entry_contract,
        entry_run.memory_effect_layout,
        entry_run.block_memory_backend_route,
        entry_run.exit_contract,
    )
}

fn execute_prepared_static_thumb_store_multiple_entry_run(
    machine: &mut GbaMachine,
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    entry_run: GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockEntryRunContract,
) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
    let Some(store_multiple_run_contract) = entry_run
        .thumb_block_transfer_run_facts
        .with_thumb_store_multiple_entry_contract(entry_contract, entry_run.exit_contract)
    else {
        return execute_prepared_static_block_memory_entry_run(machine, entry_contract, entry_run);
    };
    let prepared_run_attempt = machine.try_execute_prepared_static_thumb_store_multiple_run_contract(store_multiple_run_contract)?;
    match prepared_run_attempt {
        crate::gba_machine::arm7tdmi_prepared_block_memory_backend::GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Executed(prepared_run_step) => {
            Ok(Some(prepared_run_step))
        }
        crate::gba_machine::arm7tdmi_prepared_block_memory_backend::GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Rejected(reason) => {
            machine
                .arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason_with_class(
                    reason,
                    GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory,
                    entry_contract.instruction_address(),
                );
            Ok(None)
        }
        crate::gba_machine::arm7tdmi_prepared_block_memory_backend::GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Declined => {
            execute_prepared_static_block_memory_entry_run(machine, entry_contract, entry_run)
        }
    }
}

fn execute_prepared_static_thumb_load_multiple_entry_run(
    machine: &mut GbaMachine,
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    entry_run: GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockEntryRunContract,
) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
    let Some(load_multiple_run_contract) = entry_run
        .thumb_block_transfer_run_facts
        .with_thumb_load_multiple_entry_contract(entry_contract, entry_run.exit_contract)
    else {
        return execute_prepared_static_block_memory_entry_run(machine, entry_contract, entry_run);
    };
    let prepared_run_attempt = machine.try_execute_prepared_static_thumb_load_multiple_run_contract(load_multiple_run_contract)?;
    match prepared_run_attempt {
        crate::gba_machine::arm7tdmi_prepared_block_memory_backend::GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Executed(prepared_run_step) => {
            Ok(Some(prepared_run_step))
        }
        crate::gba_machine::arm7tdmi_prepared_block_memory_backend::GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Rejected(reason) => {
            machine
                .arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason_with_class(
                    reason,
                    GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory,
                    entry_contract.instruction_address(),
                );
            Ok(None)
        }
        crate::gba_machine::arm7tdmi_prepared_block_memory_backend::GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Declined => {
            execute_prepared_static_block_memory_entry_run(machine, entry_contract, entry_run)
        }
    }
}
