use emulation_common_effect_graph::{
    EffectGraphPreparedEffectGroupBackendChoice, EffectGraphPreparedEffectGroupMemberPayloadKind, EffectGraphPreparedEffectGroupSnapshot,
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff {
    snapshot: EffectGraphPreparedEffectGroupSnapshot,
    backend_choice: EffectGraphPreparedEffectGroupBackendChoice,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiPreparedEffectGroupSerialDispatchSummary {
    member_count: u8,
    source_instruction_count: u32,
    bulk_memory_member_count: u8,
    noop_payload_member_count: u8,
    unsupported_payload_member_count: u8,
}

pub(crate) struct GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor;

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

impl GbaMachineArm7tdmiPreparedEffectGroupSerialDispatchSummary {
    pub(crate) const fn member_count(self) -> u8 {
        self.member_count
    }

    pub(crate) const fn source_instruction_count(self) -> u32 {
        self.source_instruction_count
    }

    pub(crate) const fn bulk_memory_member_count(self) -> u8 {
        self.bulk_memory_member_count
    }

    pub(crate) const fn noop_payload_member_count(self) -> u8 {
        self.noop_payload_member_count
    }

    pub(crate) const fn unsupported_payload_member_count(self) -> u8 {
        self.unsupported_payload_member_count
    }
}

impl GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor {
    pub(crate) fn summarize_handoff(handoff: GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff) -> GbaMachineArm7tdmiPreparedEffectGroupSerialDispatchSummary {
        if !handoff.can_execute_serially() {
            return GbaMachineArm7tdmiPreparedEffectGroupSerialDispatchSummary::default();
        }

        let snapshot = handoff.snapshot();
        let mut summary = GbaMachineArm7tdmiPreparedEffectGroupSerialDispatchSummary {
            member_count: handoff.member_count(),
            ..GbaMachineArm7tdmiPreparedEffectGroupSerialDispatchSummary::default()
        };
        for member_ordinal in 0..usize::from(summary.member_count) {
            let payload_ref = snapshot.member_payload_ref(member_ordinal);
            summary.source_instruction_count = summary
                .source_instruction_count
                .saturating_add(u32::from(payload_ref.source_instruction_count()));
            match payload_ref.kind() {
                EffectGraphPreparedEffectGroupMemberPayloadKind::BulkMemory => {
                    summary.bulk_memory_member_count = summary.bulk_memory_member_count.saturating_add(1);
                }
                EffectGraphPreparedEffectGroupMemberPayloadKind::Noop => {
                    summary.noop_payload_member_count = summary.noop_payload_member_count.saturating_add(1);
                }
                EffectGraphPreparedEffectGroupMemberPayloadKind::DirectMemory
                | EffectGraphPreparedEffectGroupMemberPayloadKind::BlockMemory
                | EffectGraphPreparedEffectGroupMemberPayloadKind::RegisterOnly
                | EffectGraphPreparedEffectGroupMemberPayloadKind::ScalarInstruction
                | EffectGraphPreparedEffectGroupMemberPayloadKind::ConsoleSpecific => {
                    summary.unsupported_payload_member_count = summary.unsupported_payload_member_count.saturating_add(1);
                }
            }
        }

        summary
    }
}

#[cfg(test)]
mod tests {
    use super::{GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor, GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff};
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

    #[test]
    fn serial_executor_summary_walks_handoff_members_in_order() {
        let mut group = EffectGraphPreparedEffectGroupPlan::default();
        group.append_serial_member(
            EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(0x0800_0100, 3),
            &[EffectGraphEffectFootprint::memory_write(0x0200_0000, 16)],
        );
        group.append_serial_member(
            EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(0x0800_0104, 4),
            &[EffectGraphEffectFootprint::memory_write(0x0200_0020, 16)],
        );

        let handoff = GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff::from_snapshot(group.snapshot());
        let summary = GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor::summarize_handoff(handoff);

        assert_eq!(summary.member_count(), 2);
        assert_eq!(summary.source_instruction_count(), 7);
        assert_eq!(summary.bulk_memory_member_count(), 2);
        assert_eq!(summary.noop_payload_member_count(), 0);
        assert_eq!(summary.unsupported_payload_member_count(), 0);
    }
}
