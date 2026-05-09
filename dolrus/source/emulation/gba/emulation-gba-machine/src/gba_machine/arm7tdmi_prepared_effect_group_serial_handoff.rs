use emulation_common_effect_graph::{
    EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY, EffectGraphPreparedEffectGroupBackendChoice, EffectGraphPreparedEffectGroupSnapshot,
};

use super::arm7tdmi_prepared_effect_group_payload::GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff {
    snapshot: EffectGraphPreparedEffectGroupSnapshot,
    backend_choice: EffectGraphPreparedEffectGroupBackendChoice,
    executable_payloads: [GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload; EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY],
}

impl GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff {
    pub(crate) fn from_snapshot_and_payloads(
        snapshot: EffectGraphPreparedEffectGroupSnapshot,
        executable_payloads: [GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload; EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY],
    ) -> Self {
        let backend_choice = EffectGraphPreparedEffectGroupBackendChoice::from_snapshot(snapshot);
        Self {
            snapshot,
            backend_choice,
            executable_payloads,
        }
    }

    pub(crate) const fn is_noop(self) -> bool {
        self.snapshot.is_noop()
    }

    pub(crate) const fn snapshot(self) -> EffectGraphPreparedEffectGroupSnapshot {
        self.snapshot
    }

    pub(crate) const fn member_count(self) -> u8 {
        self.backend_choice.member_count()
    }

    pub(crate) fn executable_payload(
        &self,
        member_ordinal: usize,
    ) -> GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload {
        if member_ordinal >= usize::from(self.member_count()) || member_ordinal >= self.executable_payloads.len() {
            return GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::Noop;
        }
        self.executable_payloads[member_ordinal]
    }

    pub(crate) const fn can_execute_serially(self) -> bool {
        !self.is_noop()
    }
}
