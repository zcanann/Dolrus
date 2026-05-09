use emulation_common_effect_graph::{
    EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY, EffectGraphEffectFootprint, EffectGraphPreparedEffectGroupAppendOutcome,
    EffectGraphPreparedEffectGroupAppendOutcomeKind, EffectGraphPreparedEffectGroupMemberPayloadRef, EffectGraphPreparedEffectGroupPlan,
};

use super::arm7tdmi_prepared_effect_group_payload::GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload;
use super::arm7tdmi_prepared_effect_group_serial_handoff::GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiPreparedEffectGroupSerialBuildPlan {
    common_plan: EffectGraphPreparedEffectGroupPlan,
    executable_payloads: [GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload; EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY],
}

impl GbaMachineArm7tdmiPreparedEffectGroupSerialBuildPlan {
    pub(crate) fn append_serial_member(
        &mut self,
        payload_ref: EffectGraphPreparedEffectGroupMemberPayloadRef,
        executable_payload: GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload,
        footprints: &[EffectGraphEffectFootprint],
    ) -> EffectGraphPreparedEffectGroupAppendOutcome {
        let append_outcome = self.common_plan.append_serial_member(payload_ref, footprints);
        if prepared_group_append_outcome_records_member(append_outcome) {
            let member_ordinal = usize::from(self.common_plan.member_count().saturating_sub(1));
            if member_ordinal < self.executable_payloads.len() {
                self.executable_payloads[member_ordinal] = executable_payload;
            }
        }

        append_outcome
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn serial_handoff(self) -> GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff {
        GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff::from_snapshot_and_payloads(self.common_plan.snapshot(), self.executable_payloads)
    }
}

const fn prepared_group_append_outcome_records_member(append_outcome: EffectGraphPreparedEffectGroupAppendOutcome) -> bool {
    matches!(
        append_outcome.kind(),
        EffectGraphPreparedEffectGroupAppendOutcomeKind::Started
            | EffectGraphPreparedEffectGroupAppendOutcomeKind::AppendedParallelCandidate
            | EffectGraphPreparedEffectGroupAppendOutcomeKind::AppendedOrderedDependency
    )
}
