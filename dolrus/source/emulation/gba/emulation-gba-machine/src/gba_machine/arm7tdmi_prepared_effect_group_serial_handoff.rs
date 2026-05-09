use emulation_common_effect_graph::{EffectGraphPreparedEffectGroupBackendChoice, EffectGraphPreparedEffectGroupSnapshot};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff {
    snapshot: EffectGraphPreparedEffectGroupSnapshot,
    backend_choice: EffectGraphPreparedEffectGroupBackendChoice,
}

impl GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff {
    pub(crate) fn from_snapshot(snapshot: EffectGraphPreparedEffectGroupSnapshot) -> Self {
        let backend_choice = EffectGraphPreparedEffectGroupBackendChoice::from_snapshot(snapshot);
        Self { snapshot, backend_choice }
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

    pub(crate) const fn can_execute_serially(self) -> bool {
        !self.is_noop()
    }
}

#[cfg(test)]
mod tests {
    use super::GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff;
    use emulation_common_effect_graph::{
        EffectGraphEffectFootprint, EffectGraphPreparedEffectGroupBackendChoice, EffectGraphPreparedEffectGroupBackendChoiceKind,
        EffectGraphPreparedEffectGroupMemberPayloadKind, EffectGraphPreparedEffectGroupMemberPayloadRef, EffectGraphPreparedEffectGroupPlan,
    };

    #[test]
    fn serial_handoff_defaults_to_noop() {
        let handoff = GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff::default();

        assert!(handoff.is_noop());
        assert!(!handoff.can_execute_serially());
        assert_eq!(
            EffectGraphPreparedEffectGroupBackendChoice::from_snapshot(handoff.snapshot()).kind(),
            EffectGraphPreparedEffectGroupBackendChoiceKind::Noop
        );
        assert_eq!(handoff.member_count(), 0);
    }

    #[test]
    fn serial_handoff_preserves_snapshot_payloads_and_backend_choice() {
        let mut group = EffectGraphPreparedEffectGroupPlan::default();
        group.append_serial_member(
            EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(0x0800_0100, 2),
            &[EffectGraphEffectFootprint::memory_write(0x0200_0000, 16)],
        );
        group.append_serial_member(
            EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(0x0800_0104, 2),
            &[EffectGraphEffectFootprint::memory_write(0x0200_0020, 16)],
        );

        let handoff = GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff::from_snapshot(group.snapshot());
        let second_member_payload_ref = handoff.snapshot().member_payload_ref(1);

        assert!(handoff.can_execute_serially());
        assert_eq!(
            EffectGraphPreparedEffectGroupBackendChoice::from_snapshot(handoff.snapshot()).kind(),
            EffectGraphPreparedEffectGroupBackendChoiceKind::ParallelCandidateRegion
        );
        assert_eq!(handoff.member_count(), 2);
        assert_eq!(second_member_payload_ref.kind(), EffectGraphPreparedEffectGroupMemberPayloadKind::BulkMemory);
        assert_eq!(second_member_payload_ref.payload_identity(), 0x0800_0104);
        assert_eq!(second_member_payload_ref.source_instruction_count(), 2);
    }
}
