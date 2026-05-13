use crate::{EffectGraphEffectFootprint, EffectGraphEffectFootprintCompositionDecision, EffectGraphEffectFootprintCompositionDecisionKind};

pub const EFFECT_GRAPH_PREPARED_EFFECT_GROUP_FOOTPRINT_CAPACITY: usize = 8;
pub const EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY: usize = 8;
pub const EFFECT_GRAPH_PREPARED_EFFECT_GROUP_APPEND_OUTCOME_KIND_COUNT: usize = 7;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EffectGraphPreparedEffectGroupMemberPayloadKind {
    #[default]
    Noop,
    BulkMemory,
    DirectMemory,
    BlockMemory,
    RegisterOnly,
    ScalarInstruction,
    ConsoleSpecific,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphPreparedEffectGroupMemberPayloadRef {
    kind: EffectGraphPreparedEffectGroupMemberPayloadKind,
    payload_identity: u64,
    source_instruction_count: u16,
}

impl EffectGraphPreparedEffectGroupMemberPayloadRef {
    pub const fn new(
        kind: EffectGraphPreparedEffectGroupMemberPayloadKind,
        payload_identity: u64,
        source_instruction_count: u16,
    ) -> Self {
        Self {
            kind,
            payload_identity,
            source_instruction_count,
        }
    }

    pub const fn bulk_memory(
        payload_identity: u64,
        source_instruction_count: u16,
    ) -> Self {
        Self::new(
            EffectGraphPreparedEffectGroupMemberPayloadKind::BulkMemory,
            payload_identity,
            source_instruction_count,
        )
    }

    pub const fn kind(self) -> EffectGraphPreparedEffectGroupMemberPayloadKind {
        self.kind
    }

    pub const fn payload_identity(self) -> u64 {
        self.payload_identity
    }

    pub const fn source_instruction_count(self) -> u16 {
        self.source_instruction_count
    }

    pub const fn is_noop(self) -> bool {
        matches!(self.kind, EffectGraphPreparedEffectGroupMemberPayloadKind::Noop)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EffectGraphPreparedEffectGroupAppendOutcomeKind {
    #[default]
    Noop,
    Started,
    AppendedParallelCandidate,
    AppendedOrderedDependency,
    RejectedBarrierDependency,
    RejectedFootprintCapacity,
    RejectedGroupCapacity,
}

impl EffectGraphPreparedEffectGroupAppendOutcomeKind {
    pub const ALL: [Self; EFFECT_GRAPH_PREPARED_EFFECT_GROUP_APPEND_OUTCOME_KIND_COUNT] = [
        Self::Noop,
        Self::Started,
        Self::AppendedParallelCandidate,
        Self::AppendedOrderedDependency,
        Self::RejectedBarrierDependency,
        Self::RejectedFootprintCapacity,
        Self::RejectedGroupCapacity,
    ];

    pub const fn count_index(self) -> usize {
        match self {
            Self::Noop => 0,
            Self::Started => 1,
            Self::AppendedParallelCandidate => 2,
            Self::AppendedOrderedDependency => 3,
            Self::RejectedBarrierDependency => 4,
            Self::RejectedFootprintCapacity => 5,
            Self::RejectedGroupCapacity => 6,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Noop => "noop",
            Self::Started => "started",
            Self::AppendedParallelCandidate => "appended_parallel_candidate",
            Self::AppendedOrderedDependency => "appended_ordered_dependency",
            Self::RejectedBarrierDependency => "rejected_barrier_dependency",
            Self::RejectedFootprintCapacity => "rejected_footprint_capacity",
            Self::RejectedGroupCapacity => "rejected_group_capacity",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphPreparedEffectGroupAppendOutcome {
    kind: EffectGraphPreparedEffectGroupAppendOutcomeKind,
    composition_decision: EffectGraphEffectFootprintCompositionDecision,
}

impl EffectGraphPreparedEffectGroupAppendOutcome {
    const fn new(
        kind: EffectGraphPreparedEffectGroupAppendOutcomeKind,
        composition_decision: EffectGraphEffectFootprintCompositionDecision,
    ) -> Self {
        Self { kind, composition_decision }
    }

    pub const fn kind(self) -> EffectGraphPreparedEffectGroupAppendOutcomeKind {
        self.kind
    }

    pub const fn composition_decision(self) -> EffectGraphEffectFootprintCompositionDecision {
        self.composition_decision
    }

    pub const fn is_appended(self) -> bool {
        matches!(
            self.kind,
            EffectGraphPreparedEffectGroupAppendOutcomeKind::AppendedParallelCandidate
                | EffectGraphPreparedEffectGroupAppendOutcomeKind::AppendedOrderedDependency
        )
    }

    pub const fn is_rejected(self) -> bool {
        matches!(
            self.kind,
            EffectGraphPreparedEffectGroupAppendOutcomeKind::RejectedBarrierDependency
                | EffectGraphPreparedEffectGroupAppendOutcomeKind::RejectedFootprintCapacity
                | EffectGraphPreparedEffectGroupAppendOutcomeKind::RejectedGroupCapacity
        )
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphPreparedEffectGroupAppendSummary {
    outcome_counts: [u64; EFFECT_GRAPH_PREPARED_EFFECT_GROUP_APPEND_OUTCOME_KIND_COUNT],
}

impl EffectGraphPreparedEffectGroupAppendSummary {
    pub fn record_append_outcome(
        &mut self,
        outcome: EffectGraphPreparedEffectGroupAppendOutcome,
    ) {
        self.record_append_outcome_kind(outcome.kind());
    }

    pub fn record_append_outcome_kind(
        &mut self,
        outcome_kind: EffectGraphPreparedEffectGroupAppendOutcomeKind,
    ) {
        let outcome_kind_index = outcome_kind.count_index();
        self.outcome_counts[outcome_kind_index] = self.outcome_counts[outcome_kind_index].saturating_add(1);
    }

    pub fn merge(
        &mut self,
        other: Self,
    ) {
        for outcome_kind in EffectGraphPreparedEffectGroupAppendOutcomeKind::ALL {
            let outcome_kind_index = outcome_kind.count_index();
            self.outcome_counts[outcome_kind_index] = self.outcome_counts[outcome_kind_index].saturating_add(other.outcome_counts[outcome_kind_index]);
        }
    }

    pub const fn outcome_counts(self) -> [u64; EFFECT_GRAPH_PREPARED_EFFECT_GROUP_APPEND_OUTCOME_KIND_COUNT] {
        self.outcome_counts
    }

    pub const fn outcome_count(
        self,
        outcome_kind: EffectGraphPreparedEffectGroupAppendOutcomeKind,
    ) -> u64 {
        self.outcome_counts[outcome_kind.count_index()]
    }

    pub const fn append_attempt_count(self) -> u64 {
        self.outcome_counts[EffectGraphPreparedEffectGroupAppendOutcomeKind::Noop.count_index()]
            .saturating_add(self.outcome_counts[EffectGraphPreparedEffectGroupAppendOutcomeKind::Started.count_index()])
            .saturating_add(self.outcome_counts[EffectGraphPreparedEffectGroupAppendOutcomeKind::AppendedParallelCandidate.count_index()])
            .saturating_add(self.outcome_counts[EffectGraphPreparedEffectGroupAppendOutcomeKind::AppendedOrderedDependency.count_index()])
            .saturating_add(self.outcome_counts[EffectGraphPreparedEffectGroupAppendOutcomeKind::RejectedBarrierDependency.count_index()])
            .saturating_add(self.outcome_counts[EffectGraphPreparedEffectGroupAppendOutcomeKind::RejectedFootprintCapacity.count_index()])
            .saturating_add(self.outcome_counts[EffectGraphPreparedEffectGroupAppendOutcomeKind::RejectedGroupCapacity.count_index()])
    }

    pub const fn appended_count(self) -> u64 {
        self.outcome_counts[EffectGraphPreparedEffectGroupAppendOutcomeKind::AppendedParallelCandidate.count_index()]
            .saturating_add(self.outcome_counts[EffectGraphPreparedEffectGroupAppendOutcomeKind::AppendedOrderedDependency.count_index()])
    }

    pub const fn rejected_count(self) -> u64 {
        self.outcome_counts[EffectGraphPreparedEffectGroupAppendOutcomeKind::RejectedBarrierDependency.count_index()]
            .saturating_add(self.outcome_counts[EffectGraphPreparedEffectGroupAppendOutcomeKind::RejectedFootprintCapacity.count_index()])
            .saturating_add(self.outcome_counts[EffectGraphPreparedEffectGroupAppendOutcomeKind::RejectedGroupCapacity.count_index()])
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphPreparedEffectGroupSnapshot {
    member_count: u8,
    parallel_candidate_transition_count: u16,
    ordered_dependency_transition_count: u16,
    member_footprint_counts: [u8; EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY],
    member_footprints:
        [[EffectGraphEffectFootprint; EFFECT_GRAPH_PREPARED_EFFECT_GROUP_FOOTPRINT_CAPACITY]; EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY],
    member_payload_refs: [EffectGraphPreparedEffectGroupMemberPayloadRef; EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY],
}

impl EffectGraphPreparedEffectGroupSnapshot {
    pub const fn is_noop(self) -> bool {
        self.member_count == 0
    }

    pub const fn member_count(self) -> u8 {
        self.member_count
    }

    pub const fn parallel_candidate_transition_count(self) -> u16 {
        self.parallel_candidate_transition_count
    }

    pub const fn ordered_dependency_transition_count(self) -> u16 {
        self.ordered_dependency_transition_count
    }

    pub fn member_footprints(
        &self,
        member_ordinal: usize,
    ) -> &[EffectGraphEffectFootprint] {
        if member_ordinal >= usize::from(self.member_count) || member_ordinal >= EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY {
            return &[];
        }
        let member_footprint_count = usize::from(self.member_footprint_counts[member_ordinal]);
        &self.member_footprints[member_ordinal][..member_footprint_count]
    }

    pub fn member_payload_ref(
        &self,
        member_ordinal: usize,
    ) -> EffectGraphPreparedEffectGroupMemberPayloadRef {
        if member_ordinal >= usize::from(self.member_count) || member_ordinal >= EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY {
            return EffectGraphPreparedEffectGroupMemberPayloadRef::default();
        }
        self.member_payload_refs[member_ordinal]
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphPreparedEffectGroupPlan {
    member_count: u16,
    parallel_candidate_transition_count: u16,
    ordered_dependency_transition_count: u16,
    last_footprint_count: u8,
    last_footprints: [EffectGraphEffectFootprint; EFFECT_GRAPH_PREPARED_EFFECT_GROUP_FOOTPRINT_CAPACITY],
    member_footprint_counts: [u8; EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY],
    member_footprints:
        [[EffectGraphEffectFootprint; EFFECT_GRAPH_PREPARED_EFFECT_GROUP_FOOTPRINT_CAPACITY]; EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY],
    member_payload_refs: [EffectGraphPreparedEffectGroupMemberPayloadRef; EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY],
}

impl EffectGraphPreparedEffectGroupPlan {
    pub fn append_serial(
        &mut self,
        footprints: &[EffectGraphEffectFootprint],
    ) -> EffectGraphPreparedEffectGroupAppendOutcome {
        self.append_serial_member(EffectGraphPreparedEffectGroupMemberPayloadRef::default(), footprints)
    }

    pub fn append_serial_member(
        &mut self,
        payload_ref: EffectGraphPreparedEffectGroupMemberPayloadRef,
        footprints: &[EffectGraphEffectFootprint],
    ) -> EffectGraphPreparedEffectGroupAppendOutcome {
        let next_footprints = match PreparedEffectGroupFootprintSet::from_footprints(footprints) {
            PreparedEffectGroupFootprintSetBuildResult::Noop => {
                return EffectGraphPreparedEffectGroupAppendOutcome::default();
            }
            PreparedEffectGroupFootprintSetBuildResult::Footprints(next_footprints) => next_footprints,
            PreparedEffectGroupFootprintSetBuildResult::TooManyFootprints => {
                return EffectGraphPreparedEffectGroupAppendOutcome::new(
                    EffectGraphPreparedEffectGroupAppendOutcomeKind::RejectedFootprintCapacity,
                    EffectGraphEffectFootprintCompositionDecision::default(),
                );
            }
        };
        if self.is_noop() {
            self.record_first_member(payload_ref, next_footprints);
            return EffectGraphPreparedEffectGroupAppendOutcome::new(
                EffectGraphPreparedEffectGroupAppendOutcomeKind::Started,
                EffectGraphEffectFootprintCompositionDecision::default(),
            );
        }

        let composition_decision = EffectGraphEffectFootprintCompositionDecision::between(self.last_footprints(), next_footprints.footprints());
        match composition_decision.kind() {
            EffectGraphEffectFootprintCompositionDecisionKind::BarrierDependency => EffectGraphPreparedEffectGroupAppendOutcome::new(
                EffectGraphPreparedEffectGroupAppendOutcomeKind::RejectedBarrierDependency,
                composition_decision,
            ),
            EffectGraphEffectFootprintCompositionDecisionKind::ParallelCandidate => {
                if self.is_full() {
                    return EffectGraphPreparedEffectGroupAppendOutcome::new(
                        EffectGraphPreparedEffectGroupAppendOutcomeKind::RejectedGroupCapacity,
                        composition_decision,
                    );
                }
                self.parallel_candidate_transition_count = self.parallel_candidate_transition_count.saturating_add(1);
                self.record_next_member(payload_ref, next_footprints);
                EffectGraphPreparedEffectGroupAppendOutcome::new(
                    EffectGraphPreparedEffectGroupAppendOutcomeKind::AppendedParallelCandidate,
                    composition_decision,
                )
            }
            EffectGraphEffectFootprintCompositionDecisionKind::OrderedDependency => {
                if self.is_full() {
                    return EffectGraphPreparedEffectGroupAppendOutcome::new(
                        EffectGraphPreparedEffectGroupAppendOutcomeKind::RejectedGroupCapacity,
                        composition_decision,
                    );
                }
                self.ordered_dependency_transition_count = self.ordered_dependency_transition_count.saturating_add(1);
                self.record_next_member(payload_ref, next_footprints);
                EffectGraphPreparedEffectGroupAppendOutcome::new(
                    EffectGraphPreparedEffectGroupAppendOutcomeKind::AppendedOrderedDependency,
                    composition_decision,
                )
            }
            EffectGraphEffectFootprintCompositionDecisionKind::Noop => {
                self.record_next_member(payload_ref, next_footprints);
                EffectGraphPreparedEffectGroupAppendOutcome::new(EffectGraphPreparedEffectGroupAppendOutcomeKind::Started, composition_decision)
            }
        }
    }

    pub fn append_serial_or_restart(
        &mut self,
        footprints: &[EffectGraphEffectFootprint],
    ) -> EffectGraphPreparedEffectGroupAppendOutcome {
        self.append_serial_member_or_restart(EffectGraphPreparedEffectGroupMemberPayloadRef::default(), footprints)
    }

    pub fn append_serial_member_or_restart(
        &mut self,
        payload_ref: EffectGraphPreparedEffectGroupMemberPayloadRef,
        footprints: &[EffectGraphEffectFootprint],
    ) -> EffectGraphPreparedEffectGroupAppendOutcome {
        let outcome = self.append_serial_member(payload_ref, footprints);
        if matches!(
            outcome.kind(),
            EffectGraphPreparedEffectGroupAppendOutcomeKind::RejectedBarrierDependency
                | EffectGraphPreparedEffectGroupAppendOutcomeKind::RejectedFootprintCapacity
                | EffectGraphPreparedEffectGroupAppendOutcomeKind::RejectedGroupCapacity
        ) {
            self.reset();
            return self.append_serial_member(payload_ref, footprints);
        }
        outcome
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub const fn is_noop(self) -> bool {
        self.member_count == 0
    }

    pub const fn is_full(self) -> bool {
        self.member_count as usize >= EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY
    }

    pub const fn member_count(self) -> u16 {
        self.member_count
    }

    pub const fn parallel_candidate_transition_count(self) -> u16 {
        self.parallel_candidate_transition_count
    }

    pub const fn ordered_dependency_transition_count(self) -> u16 {
        self.ordered_dependency_transition_count
    }

    pub fn last_footprints(&self) -> &[EffectGraphEffectFootprint] {
        &self.last_footprints[..usize::from(self.last_footprint_count)]
    }

    pub fn member_footprints(
        &self,
        member_ordinal: usize,
    ) -> &[EffectGraphEffectFootprint] {
        if member_ordinal >= usize::from(self.member_count) || member_ordinal >= EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY {
            return &[];
        }
        let member_footprint_count = usize::from(self.member_footprint_counts[member_ordinal]);
        &self.member_footprints[member_ordinal][..member_footprint_count]
    }

    pub fn snapshot(&self) -> EffectGraphPreparedEffectGroupSnapshot {
        EffectGraphPreparedEffectGroupSnapshot {
            member_count: self
                .member_count
                .min(EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY as u16) as u8,
            parallel_candidate_transition_count: self.parallel_candidate_transition_count,
            ordered_dependency_transition_count: self.ordered_dependency_transition_count,
            member_footprint_counts: self.member_footprint_counts,
            member_footprints: self.member_footprints,
            member_payload_refs: self.member_payload_refs,
        }
    }

    fn record_first_member(
        &mut self,
        payload_ref: EffectGraphPreparedEffectGroupMemberPayloadRef,
        footprints: PreparedEffectGroupFootprintSet,
    ) {
        self.store_member(0, payload_ref, footprints);
        self.member_count = 1;
        self.store_last_footprints(footprints);
    }

    fn record_next_member(
        &mut self,
        payload_ref: EffectGraphPreparedEffectGroupMemberPayloadRef,
        footprints: PreparedEffectGroupFootprintSet,
    ) {
        self.store_member(usize::from(self.member_count), payload_ref, footprints);
        self.member_count = self.member_count.saturating_add(1);
        self.store_last_footprints(footprints);
    }

    fn store_member(
        &mut self,
        member_ordinal: usize,
        payload_ref: EffectGraphPreparedEffectGroupMemberPayloadRef,
        footprints: PreparedEffectGroupFootprintSet,
    ) {
        if member_ordinal >= EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY {
            return;
        }
        self.member_footprint_counts[member_ordinal] = footprints.footprint_count;
        self.member_footprints[member_ordinal] = footprints.footprints;
        self.member_payload_refs[member_ordinal] = payload_ref;
    }

    fn store_last_footprints(
        &mut self,
        footprints: PreparedEffectGroupFootprintSet,
    ) {
        self.last_footprint_count = footprints.footprint_count;
        self.last_footprints = footprints.footprints;
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct PreparedEffectGroupFootprintSet {
    footprint_count: u8,
    footprints: [EffectGraphEffectFootprint; EFFECT_GRAPH_PREPARED_EFFECT_GROUP_FOOTPRINT_CAPACITY],
}

impl PreparedEffectGroupFootprintSet {
    fn from_footprints(footprints: &[EffectGraphEffectFootprint]) -> PreparedEffectGroupFootprintSetBuildResult {
        let mut footprint_set = Self::default();
        for footprint in footprints.iter().copied() {
            if footprint.is_noop() {
                continue;
            }
            let footprint_index = usize::from(footprint_set.footprint_count);
            if footprint_index >= EFFECT_GRAPH_PREPARED_EFFECT_GROUP_FOOTPRINT_CAPACITY {
                return PreparedEffectGroupFootprintSetBuildResult::TooManyFootprints;
            }
            footprint_set.footprints[footprint_index] = footprint;
            footprint_set.footprint_count = footprint_set.footprint_count.saturating_add(1);
        }
        if footprint_set.footprint_count == 0 {
            PreparedEffectGroupFootprintSetBuildResult::Noop
        } else {
            PreparedEffectGroupFootprintSetBuildResult::Footprints(footprint_set)
        }
    }

    fn footprints(&self) -> &[EffectGraphEffectFootprint] {
        &self.footprints[..usize::from(self.footprint_count)]
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PreparedEffectGroupFootprintSetBuildResult {
    Noop,
    Footprints(PreparedEffectGroupFootprintSet),
    TooManyFootprints,
}

#[cfg(test)]
mod tests {
    use super::{
        EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY, EffectGraphPreparedEffectGroupAppendOutcomeKind, EffectGraphPreparedEffectGroupAppendSummary,
        EffectGraphPreparedEffectGroupMemberPayloadKind, EffectGraphPreparedEffectGroupMemberPayloadRef, EffectGraphPreparedEffectGroupPlan,
    };
    use crate::{EffectGraphEffectBarrierKind, EffectGraphEffectFootprint, EffectGraphEffectFootprintCompositionDecisionKind};

    #[test]
    fn serial_group_starts_with_first_non_noop_footprint_set() {
        let mut group = EffectGraphPreparedEffectGroupPlan::default();
        let footprints = [
            EffectGraphEffectFootprint::noop(),
            EffectGraphEffectFootprint::memory_write(0x0200_0000, 16),
        ];

        let outcome = group.append_serial(&footprints);

        assert_eq!(outcome.kind(), EffectGraphPreparedEffectGroupAppendOutcomeKind::Started);
        assert_eq!(group.member_count(), 1);
        assert_eq!(group.last_footprints().len(), 1);
        assert_eq!(group.member_footprints(0), &[EffectGraphEffectFootprint::memory_write(0x0200_0000, 16)]);
    }

    #[test]
    fn serial_group_appends_disjoint_work_as_parallel_candidate() {
        let mut group = EffectGraphPreparedEffectGroupPlan::default();
        let left_footprints = [EffectGraphEffectFootprint::memory_write(0x0200_0000, 16)];
        let right_footprints = [EffectGraphEffectFootprint::memory_write(0x0200_0020, 16)];

        assert_eq!(
            group.append_serial(&left_footprints).kind(),
            EffectGraphPreparedEffectGroupAppendOutcomeKind::Started
        );
        let outcome = group.append_serial(&right_footprints);

        assert_eq!(outcome.kind(), EffectGraphPreparedEffectGroupAppendOutcomeKind::AppendedParallelCandidate);
        assert_eq!(
            outcome.composition_decision().kind(),
            EffectGraphEffectFootprintCompositionDecisionKind::ParallelCandidate
        );
        assert_eq!(group.member_count(), 2);
        assert_eq!(group.parallel_candidate_transition_count(), 1);
        assert_eq!(group.ordered_dependency_transition_count(), 0);
        assert_eq!(group.member_footprints(0), &left_footprints);
        assert_eq!(group.member_footprints(1), &right_footprints);
    }

    #[test]
    fn serial_group_appends_conflicting_work_as_ordered_dependency() {
        let mut group = EffectGraphPreparedEffectGroupPlan::default();
        let left_footprints = [EffectGraphEffectFootprint::memory_read(0x0200_0000, 16)];
        let right_footprints = [EffectGraphEffectFootprint::memory_write(0x0200_0008, 16)];

        group.append_serial(&left_footprints);
        let outcome = group.append_serial(&right_footprints);

        assert_eq!(outcome.kind(), EffectGraphPreparedEffectGroupAppendOutcomeKind::AppendedOrderedDependency);
        assert_eq!(group.member_count(), 2);
        assert_eq!(group.parallel_candidate_transition_count(), 0);
        assert_eq!(group.ordered_dependency_transition_count(), 1);
    }

    #[test]
    fn serial_group_rejects_barriers_without_mutating_existing_group() {
        let mut group = EffectGraphPreparedEffectGroupPlan::default();
        let left_footprints = [EffectGraphEffectFootprint::memory_write(0x0200_0000, 16)];
        let barrier_footprints = [EffectGraphEffectFootprint::barrier(
            EffectGraphEffectBarrierKind::UnknownAlias,
        )];

        group.append_serial(&left_footprints);
        let outcome = group.append_serial(&barrier_footprints);

        assert_eq!(outcome.kind(), EffectGraphPreparedEffectGroupAppendOutcomeKind::RejectedBarrierDependency);
        assert!(outcome.is_rejected());
        assert_eq!(group.member_count(), 1);
        assert_eq!(group.last_footprints(), &left_footprints);
    }

    #[test]
    fn serial_group_restart_starts_new_group_after_barrier_rejection() {
        let mut group = EffectGraphPreparedEffectGroupPlan::default();
        let left_footprints = [EffectGraphEffectFootprint::memory_write(0x0200_0000, 16)];
        let barrier_footprints = [EffectGraphEffectFootprint::barrier(
            EffectGraphEffectBarrierKind::UnknownAlias,
        )];

        group.append_serial(&left_footprints);
        let outcome = group.append_serial_or_restart(&barrier_footprints);

        assert_eq!(outcome.kind(), EffectGraphPreparedEffectGroupAppendOutcomeKind::Started);
        assert_eq!(group.member_count(), 1);
        assert_eq!(group.last_footprints(), &barrier_footprints);
    }

    #[test]
    fn serial_group_ignores_noop_append() {
        let mut group = EffectGraphPreparedEffectGroupPlan::default();
        let outcome = group.append_serial(&[EffectGraphEffectFootprint::noop()]);

        assert_eq!(outcome.kind(), EffectGraphPreparedEffectGroupAppendOutcomeKind::Noop);
        assert!(group.is_noop());
    }

    #[test]
    fn serial_group_rejects_member_capacity_without_mutating_existing_group() {
        let mut group = EffectGraphPreparedEffectGroupPlan::default();
        for member_ordinal in 0..EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY {
            let member_address = 0x0200_0000 + (member_ordinal as u64 * 0x20);
            let append_outcome = group.append_serial(&[EffectGraphEffectFootprint::memory_write(member_address, 16)]);
            assert!(!append_outcome.is_rejected());
        }
        let overflowing_footprints = [EffectGraphEffectFootprint::memory_write(0x0200_1000, 16)];

        let outcome = group.append_serial(&overflowing_footprints);

        assert_eq!(outcome.kind(), EffectGraphPreparedEffectGroupAppendOutcomeKind::RejectedGroupCapacity);
        assert!(outcome.is_rejected());
        assert!(group.is_full());
        assert_eq!(group.member_count(), EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY as u16);
        assert_eq!(group.member_footprints(EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY), &[]);
        assert_ne!(
            group.last_footprints(),
            &overflowing_footprints,
            "Rejected members must not replace the payload tail."
        );
    }

    #[test]
    fn serial_group_restart_starts_new_group_after_member_capacity_rejection() {
        let mut group = EffectGraphPreparedEffectGroupPlan::default();
        for member_ordinal in 0..EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY {
            let member_address = 0x0200_0000 + (member_ordinal as u64 * 0x20);
            group.append_serial(&[EffectGraphEffectFootprint::memory_write(member_address, 16)]);
        }
        let overflowing_footprints = [EffectGraphEffectFootprint::memory_write(0x0200_1000, 16)];

        let outcome = group.append_serial_or_restart(&overflowing_footprints);

        assert_eq!(outcome.kind(), EffectGraphPreparedEffectGroupAppendOutcomeKind::Started);
        assert_eq!(group.member_count(), 1);
        assert_eq!(group.member_footprints(0), &overflowing_footprints);
    }

    #[test]
    fn serial_group_snapshot_preserves_accepted_member_payloads() {
        let mut group = EffectGraphPreparedEffectGroupPlan::default();
        let left_footprints = [EffectGraphEffectFootprint::memory_write(0x0200_0000, 16)];
        let right_footprints = [EffectGraphEffectFootprint::memory_write(0x0200_0020, 16)];

        group.append_serial(&left_footprints);
        group.append_serial(&right_footprints);
        let snapshot = group.snapshot();
        group.reset();

        assert!(!snapshot.is_noop());
        assert_eq!(snapshot.member_count(), 2);
        assert_eq!(snapshot.parallel_candidate_transition_count(), 1);
        assert_eq!(snapshot.ordered_dependency_transition_count(), 0);
        assert_eq!(snapshot.member_footprints(0), &left_footprints);
        assert_eq!(snapshot.member_footprints(1), &right_footprints);
        assert_eq!(snapshot.member_footprints(2), &[]);
        assert!(group.is_noop());
    }

    #[test]
    fn serial_group_snapshot_preserves_member_payload_refs() {
        let mut group = EffectGraphPreparedEffectGroupPlan::default();
        let first_payload_ref = EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(0x4000, 2);
        let second_payload_ref =
            EffectGraphPreparedEffectGroupMemberPayloadRef::new(EffectGraphPreparedEffectGroupMemberPayloadKind::ConsoleSpecific, 0x5000, 1);
        let first_footprints = [EffectGraphEffectFootprint::memory_write(0x0200_0000, 16)];
        let second_footprints = [EffectGraphEffectFootprint::memory_write(0x0200_0020, 16)];

        group.append_serial_member(first_payload_ref, &first_footprints);
        group.append_serial_member(second_payload_ref, &second_footprints);
        let snapshot = group.snapshot();

        assert_eq!(snapshot.member_payload_ref(0), first_payload_ref);
        assert_eq!(
            snapshot.member_payload_ref(0).kind(),
            EffectGraphPreparedEffectGroupMemberPayloadKind::BulkMemory
        );
        assert_eq!(snapshot.member_payload_ref(0).payload_identity(), 0x4000);
        assert_eq!(snapshot.member_payload_ref(0).source_instruction_count(), 2);
        assert_eq!(snapshot.member_payload_ref(1), second_payload_ref);
        assert!(snapshot.member_payload_ref(2).is_noop());
    }

    #[test]
    fn append_summary_records_group_outcomes() {
        let mut group = EffectGraphPreparedEffectGroupPlan::default();
        let mut summary = EffectGraphPreparedEffectGroupAppendSummary::default();
        let first_footprints = [EffectGraphEffectFootprint::memory_write(0x0200_0000, 16)];
        let disjoint_footprints = [EffectGraphEffectFootprint::memory_write(0x0200_0020, 16)];
        let conflicting_footprints = [EffectGraphEffectFootprint::memory_read(0x0200_0020, 16)];
        let barrier_footprints = [EffectGraphEffectFootprint::barrier(
            EffectGraphEffectBarrierKind::UnknownAlias,
        )];

        summary.record_append_outcome(group.append_serial(&[EffectGraphEffectFootprint::noop()]));
        summary.record_append_outcome(group.append_serial(&first_footprints));
        summary.record_append_outcome(group.append_serial(&disjoint_footprints));
        summary.record_append_outcome(group.append_serial(&conflicting_footprints));
        summary.record_append_outcome(group.append_serial(&barrier_footprints));

        assert_eq!(summary.outcome_count(EffectGraphPreparedEffectGroupAppendOutcomeKind::Noop), 1);
        assert_eq!(summary.outcome_count(EffectGraphPreparedEffectGroupAppendOutcomeKind::Started), 1);
        assert_eq!(
            summary.outcome_count(EffectGraphPreparedEffectGroupAppendOutcomeKind::AppendedParallelCandidate),
            1
        );
        assert_eq!(
            summary.outcome_count(EffectGraphPreparedEffectGroupAppendOutcomeKind::AppendedOrderedDependency),
            1
        );
        assert_eq!(
            summary.outcome_count(EffectGraphPreparedEffectGroupAppendOutcomeKind::RejectedBarrierDependency),
            1
        );
        assert_eq!(summary.append_attempt_count(), 5);
        assert_eq!(summary.appended_count(), 2);
        assert_eq!(summary.rejected_count(), 1);
    }

    #[test]
    fn append_summary_merges_counts() {
        let mut summary = EffectGraphPreparedEffectGroupAppendSummary::default();
        let mut other_summary = EffectGraphPreparedEffectGroupAppendSummary::default();

        summary.record_append_outcome_kind(EffectGraphPreparedEffectGroupAppendOutcomeKind::Started);
        other_summary.record_append_outcome_kind(EffectGraphPreparedEffectGroupAppendOutcomeKind::Started);
        other_summary.record_append_outcome_kind(EffectGraphPreparedEffectGroupAppendOutcomeKind::RejectedFootprintCapacity);
        other_summary.record_append_outcome_kind(EffectGraphPreparedEffectGroupAppendOutcomeKind::RejectedGroupCapacity);
        summary.merge(other_summary);

        assert_eq!(summary.outcome_count(EffectGraphPreparedEffectGroupAppendOutcomeKind::Started), 2);
        assert_eq!(
            summary.outcome_count(EffectGraphPreparedEffectGroupAppendOutcomeKind::RejectedFootprintCapacity),
            1
        );
        assert_eq!(summary.outcome_count(EffectGraphPreparedEffectGroupAppendOutcomeKind::RejectedGroupCapacity), 1);
        assert_eq!(summary.rejected_count(), 2);
    }
}
