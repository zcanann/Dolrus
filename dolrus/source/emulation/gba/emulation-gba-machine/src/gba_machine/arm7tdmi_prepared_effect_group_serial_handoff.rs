use emulation_common_effect_graph::{
    EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY, EffectGraphEffectFootprint, EffectGraphPreparedEffectGroupAppendOutcome,
    EffectGraphPreparedEffectGroupAppendOutcomeKind, EffectGraphPreparedEffectGroupBackendChoice, EffectGraphPreparedEffectGroupMemberPayloadKind,
    EffectGraphPreparedEffectGroupMemberPayloadRef, EffectGraphPreparedEffectGroupPlan, EffectGraphPreparedEffectGroupSnapshot,
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind {
    #[default]
    Noop,
    Fill,
    Copy,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload {
    kind: GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind,
    instruction_address: u32,
    transfer_byte_count: u32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload {
    #[default]
    Noop,
    BulkMemory(GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload),
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiPreparedEffectGroupSerialBuildPlan {
    common_plan: EffectGraphPreparedEffectGroupPlan,
    executable_payloads: [GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload; EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY],
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff {
    snapshot: EffectGraphPreparedEffectGroupSnapshot,
    backend_choice: EffectGraphPreparedEffectGroupBackendChoice,
    executable_payloads: [GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload; EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY],
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiPreparedEffectGroupSerialDispatchSummary {
    member_count: u8,
    source_instruction_count: u32,
    bulk_memory_member_count: u8,
    bulk_memory_fill_member_count: u8,
    bulk_memory_copy_member_count: u8,
    bulk_memory_transfer_byte_count: u64,
    bulk_memory_instruction_address_sum: u64,
    noop_payload_member_count: u8,
    unsupported_payload_member_count: u8,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum GbaMachineArm7tdmiPreparedEffectGroupSerialDecisionKind {
    #[default]
    Noop,
    ExecutableBulkMemory,
    UnsupportedPayloads,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiPreparedEffectGroupSerialDecision {
    kind: GbaMachineArm7tdmiPreparedEffectGroupSerialDecisionKind,
    summary: GbaMachineArm7tdmiPreparedEffectGroupSerialDispatchSummary,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionPlan {
    member_count: u8,
    source_instruction_count: u32,
    transfer_byte_count: u64,
    member_payloads: [GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload; EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY],
}

pub(crate) struct GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor;

impl GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload {
    pub(crate) const fn fill(
        instruction_address: u32,
        transfer_byte_count: u32,
    ) -> Self {
        Self {
            kind: GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Fill,
            instruction_address,
            transfer_byte_count,
        }
    }

    pub(crate) const fn copy(
        instruction_address: u32,
        transfer_byte_count: u32,
    ) -> Self {
        Self {
            kind: GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Copy,
            instruction_address,
            transfer_byte_count,
        }
    }
}

impl GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload {
    pub(crate) const fn bulk_memory(payload: GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload) -> Self {
        Self::BulkMemory(payload)
    }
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

    pub(crate) const fn bulk_memory_fill_member_count(self) -> u8 {
        self.bulk_memory_fill_member_count
    }

    pub(crate) const fn bulk_memory_copy_member_count(self) -> u8 {
        self.bulk_memory_copy_member_count
    }

    pub(crate) const fn bulk_memory_transfer_byte_count(self) -> u64 {
        self.bulk_memory_transfer_byte_count
    }

    pub(crate) const fn bulk_memory_instruction_address_sum(self) -> u64 {
        self.bulk_memory_instruction_address_sum
    }

    pub(crate) const fn noop_payload_member_count(self) -> u8 {
        self.noop_payload_member_count
    }

    pub(crate) const fn unsupported_payload_member_count(self) -> u8 {
        self.unsupported_payload_member_count
    }

    pub(crate) const fn all_members_are_executable_bulk_memory(self) -> bool {
        self.member_count != 0
            && self.bulk_memory_member_count == self.member_count
            && self.noop_payload_member_count == 0
            && self.unsupported_payload_member_count == 0
    }
}

impl GbaMachineArm7tdmiPreparedEffectGroupSerialDecisionKind {
    pub(crate) const fn count_ordinal(self) -> usize {
        match self {
            Self::Noop => 0,
            Self::ExecutableBulkMemory => 1,
            Self::UnsupportedPayloads => 2,
        }
    }
}

impl GbaMachineArm7tdmiPreparedEffectGroupSerialDecision {
    pub(crate) const fn from_summary(summary: GbaMachineArm7tdmiPreparedEffectGroupSerialDispatchSummary) -> Self {
        let kind = if summary.member_count == 0 {
            GbaMachineArm7tdmiPreparedEffectGroupSerialDecisionKind::Noop
        } else if summary.all_members_are_executable_bulk_memory() {
            GbaMachineArm7tdmiPreparedEffectGroupSerialDecisionKind::ExecutableBulkMemory
        } else {
            GbaMachineArm7tdmiPreparedEffectGroupSerialDecisionKind::UnsupportedPayloads
        };
        Self { kind, summary }
    }

    pub(crate) const fn kind(self) -> GbaMachineArm7tdmiPreparedEffectGroupSerialDecisionKind {
        self.kind
    }

    pub(crate) const fn summary(self) -> GbaMachineArm7tdmiPreparedEffectGroupSerialDispatchSummary {
        self.summary
    }

    pub(crate) const fn can_execute_bulk_memory(self) -> bool {
        matches!(self.kind, GbaMachineArm7tdmiPreparedEffectGroupSerialDecisionKind::ExecutableBulkMemory)
    }
}

impl GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionPlan {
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

impl GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor {
    pub(crate) fn decide_handoff(handoff: GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff) -> GbaMachineArm7tdmiPreparedEffectGroupSerialDecision {
        GbaMachineArm7tdmiPreparedEffectGroupSerialDecision::from_summary(Self::summarize_handoff(handoff))
    }

    pub(crate) fn try_build_bulk_execution_plan(
        handoff: GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff
    ) -> Option<GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionPlan> {
        let decision = Self::decide_handoff(handoff);
        if !decision.can_execute_bulk_memory() {
            return None;
        }

        let summary = decision.summary();
        let mut plan = GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionPlan {
            member_count: summary.member_count(),
            source_instruction_count: summary.source_instruction_count(),
            transfer_byte_count: summary.bulk_memory_transfer_byte_count(),
            ..GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionPlan::default()
        };
        for member_ordinal in 0..usize::from(summary.member_count()) {
            let GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::BulkMemory(payload) = handoff.executable_payload(member_ordinal) else {
                return None;
            };
            plan.member_payloads[member_ordinal] = payload;
        }

        Some(plan)
    }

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
            let executable_payload = handoff.executable_payload(member_ordinal);
            summary.source_instruction_count = summary
                .source_instruction_count
                .saturating_add(u32::from(payload_ref.source_instruction_count()));
            match executable_payload {
                GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::BulkMemory(payload) => {
                    summary.bulk_memory_member_count = summary.bulk_memory_member_count.saturating_add(1);
                    summary.bulk_memory_transfer_byte_count = summary
                        .bulk_memory_transfer_byte_count
                        .saturating_add(u64::from(payload.transfer_byte_count));
                    summary.bulk_memory_instruction_address_sum = summary
                        .bulk_memory_instruction_address_sum
                        .saturating_add(u64::from(payload.instruction_address));
                    match payload.kind {
                        GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Fill => {
                            summary.bulk_memory_fill_member_count = summary.bulk_memory_fill_member_count.saturating_add(1);
                        }
                        GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Copy => {
                            summary.bulk_memory_copy_member_count = summary.bulk_memory_copy_member_count.saturating_add(1);
                        }
                        GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Noop => {
                            summary.unsupported_payload_member_count = summary.unsupported_payload_member_count.saturating_add(1);
                        }
                    }
                }
                GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::Noop if payload_ref.kind() == EffectGraphPreparedEffectGroupMemberPayloadKind::Noop => {
                    summary.noop_payload_member_count = summary.noop_payload_member_count.saturating_add(1);
                }
                GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::Noop => {
                    summary.unsupported_payload_member_count = summary.unsupported_payload_member_count.saturating_add(1);
                }
            }
        }

        summary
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

#[cfg(test)]
mod tests {
    use super::{
        GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload, GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload,
        GbaMachineArm7tdmiPreparedEffectGroupSerialBuildPlan, GbaMachineArm7tdmiPreparedEffectGroupSerialDecisionKind,
        GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor, GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff,
    };
    use emulation_common_effect_graph::{
        EffectGraphEffectFootprint, EffectGraphPreparedEffectGroupBackendChoice, EffectGraphPreparedEffectGroupBackendChoiceKind,
        EffectGraphPreparedEffectGroupMemberPayloadKind, EffectGraphPreparedEffectGroupMemberPayloadRef,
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
        let mut group = GbaMachineArm7tdmiPreparedEffectGroupSerialBuildPlan::default();
        group.append_serial_member(
            EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(0x0800_0100, 2),
            GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::Noop,
            &[EffectGraphEffectFootprint::memory_write(0x0200_0000, 16)],
        );
        group.append_serial_member(
            EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(0x0800_0104, 2),
            GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::Noop,
            &[EffectGraphEffectFootprint::memory_write(0x0200_0020, 16)],
        );

        let handoff = group.serial_handoff();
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
        let mut group = GbaMachineArm7tdmiPreparedEffectGroupSerialBuildPlan::default();
        group.append_serial_member(
            EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(0x0800_0100, 3),
            GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::bulk_memory(GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload::fill(0x0800_0100, 12)),
            &[EffectGraphEffectFootprint::memory_write(0x0200_0000, 16)],
        );
        group.append_serial_member(
            EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(0x0800_0104, 4),
            GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::bulk_memory(GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload::copy(0x0800_0104, 16)),
            &[EffectGraphEffectFootprint::memory_write(0x0200_0020, 16)],
        );

        let handoff = group.serial_handoff();
        let summary = GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor::summarize_handoff(handoff);
        let decision = GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor::decide_handoff(handoff);
        let bulk_execution_plan =
            GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor::try_build_bulk_execution_plan(handoff).expect("expected executable bulk memory handoff");

        assert_eq!(summary.member_count(), 2);
        assert_eq!(summary.source_instruction_count(), 7);
        assert_eq!(summary.bulk_memory_member_count(), 2);
        assert_eq!(summary.bulk_memory_fill_member_count(), 1);
        assert_eq!(summary.bulk_memory_copy_member_count(), 1);
        assert_eq!(summary.bulk_memory_transfer_byte_count(), 28);
        assert_eq!(summary.bulk_memory_instruction_address_sum(), 0x1000_0204);
        assert_eq!(summary.noop_payload_member_count(), 0);
        assert_eq!(summary.unsupported_payload_member_count(), 0);
        assert!(summary.all_members_are_executable_bulk_memory());
        assert_eq!(decision.kind(), GbaMachineArm7tdmiPreparedEffectGroupSerialDecisionKind::ExecutableBulkMemory);
        assert!(decision.can_execute_bulk_memory());
        assert_eq!(decision.summary(), summary);
        assert_eq!(bulk_execution_plan.member_count(), 2);
        assert_eq!(bulk_execution_plan.source_instruction_count(), 7);
        assert_eq!(bulk_execution_plan.transfer_byte_count(), 28);
    }
}
