use common_types::ArenaHandle;
use emulation_common_effect_graph_representations::{EffectGraphMemoryEffectLayout, EffectGraphPreparedExitContract};

use crate::gba_machine::arm7tdmi_effect_block::{
    GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute, GbaMachineArm7tdmiPreparedExecutionBlockSpanMember, GbaMachineArm7tdmiPreparedMemoryEntryKind,
};
use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticEntryContract;

use super::prepared_static_execution_block_trusted_exit::GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanTrustedExit;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract {
    pub(super) entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    pub(super) memory_effect_layout: EffectGraphMemoryEffectLayout,
    pub(super) exit_contract: EffectGraphPreparedExitContract,
    pub(super) prepared_direct_memory_payload_handle: ArenaHandle,
    pub(super) direct_memory_payload_route: GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute,
    pub(super) trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanTrustedExit>,
    pub(super) op_count: u16,
}

impl GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract {
    pub(super) fn from_singleton_span_member_after_entry_source_guard(
        span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
        trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanTrustedExit>,
    ) -> Option<Self> {
        if span_member.is_dummy()
            || span_member.block_op_offset() != 0
            || span_member.memory_entry_kind() != GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory
            || !runtime_window_lease.has_cycle_budget()
        {
            return None;
        }

        let op_count = span_member.op_count();
        if op_count == 0 {
            return None;
        }

        Some(Self {
            entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract::trusted_span_member(span_member, runtime_window_lease),
            memory_effect_layout: span_member.memory_effect_layout(),
            exit_contract: span_member.exit_contract(),
            prepared_direct_memory_payload_handle: span_member.prepared_direct_memory_payload_handle(),
            direct_memory_payload_route: span_member.direct_memory_payload_route(),
            trusted_static_exit,
            op_count,
        })
    }
}
