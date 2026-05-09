use emulation_common_effect_graph::EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY;

use super::arm7tdmi_prepared_effect_group_payload::{
    GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload, GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload,
};
use super::arm7tdmi_prepared_effect_group_serial_handoff::GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff;
use super::arm7tdmi_prepared_effect_group_serial_summary::GbaMachineArm7tdmiPreparedEffectGroupSerialDispatchSummary;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionPlan {
    member_count: u8,
    source_instruction_count: u32,
    transfer_byte_count: u64,
    member_payloads: [GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload; EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY],
}

impl GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionPlan {
    pub(super) fn from_summary_and_handoff(
        summary: GbaMachineArm7tdmiPreparedEffectGroupSerialDispatchSummary,
        handoff: GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff,
    ) -> Option<Self> {
        let mut plan = Self {
            member_count: summary.member_count(),
            source_instruction_count: summary.source_instruction_count(),
            transfer_byte_count: summary.bulk_memory_transfer_byte_count(),
            ..Self::default()
        };
        for member_ordinal in 0..usize::from(summary.member_count()) {
            let GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::BulkMemory(payload) = handoff.executable_payload(member_ordinal) else {
                return None;
            };
            plan.member_payloads[member_ordinal] = payload;
        }

        Some(plan)
    }

    pub(crate) const fn member_count(self) -> u8 {
        self.member_count
    }

    pub(crate) const fn source_instruction_count(self) -> u32 {
        self.source_instruction_count
    }

    pub(crate) const fn transfer_byte_count(self) -> u64 {
        self.transfer_byte_count
    }
}
