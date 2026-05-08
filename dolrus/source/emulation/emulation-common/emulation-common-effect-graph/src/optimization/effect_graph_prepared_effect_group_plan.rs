use crate::{EffectGraphEffectFootprint, EffectGraphEffectFootprintCompositionDecision, EffectGraphEffectFootprintCompositionDecisionKind};

pub const EFFECT_GRAPH_PREPARED_EFFECT_GROUP_FOOTPRINT_CAPACITY: usize = 8;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EffectGraphPreparedEffectGroupAppendOutcomeKind {
    #[default]
    Noop,
    Started,
    AppendedParallelCandidate,
    AppendedOrderedDependency,
    RejectedBarrierDependency,
    RejectedFootprintCapacity,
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
        )
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphPreparedEffectGroupPlan {
    member_count: u16,
    parallel_candidate_transition_count: u16,
    ordered_dependency_transition_count: u16,
    last_footprint_count: u8,
    last_footprints: [EffectGraphEffectFootprint; EFFECT_GRAPH_PREPARED_EFFECT_GROUP_FOOTPRINT_CAPACITY],
}

impl EffectGraphPreparedEffectGroupPlan {
    pub fn append_serial(
        &mut self,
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
            self.record_first_member(next_footprints);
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
                self.parallel_candidate_transition_count = self.parallel_candidate_transition_count.saturating_add(1);
                self.record_next_member(next_footprints);
                EffectGraphPreparedEffectGroupAppendOutcome::new(
                    EffectGraphPreparedEffectGroupAppendOutcomeKind::AppendedParallelCandidate,
                    composition_decision,
                )
            }
            EffectGraphEffectFootprintCompositionDecisionKind::OrderedDependency => {
                self.ordered_dependency_transition_count = self.ordered_dependency_transition_count.saturating_add(1);
                self.record_next_member(next_footprints);
                EffectGraphPreparedEffectGroupAppendOutcome::new(
                    EffectGraphPreparedEffectGroupAppendOutcomeKind::AppendedOrderedDependency,
                    composition_decision,
                )
            }
            EffectGraphEffectFootprintCompositionDecisionKind::Noop => {
                self.record_next_member(next_footprints);
                EffectGraphPreparedEffectGroupAppendOutcome::new(EffectGraphPreparedEffectGroupAppendOutcomeKind::Started, composition_decision)
            }
        }
    }

    pub fn append_serial_or_restart(
        &mut self,
        footprints: &[EffectGraphEffectFootprint],
    ) -> EffectGraphPreparedEffectGroupAppendOutcome {
        let outcome = self.append_serial(footprints);
        if matches!(
            outcome.kind(),
            EffectGraphPreparedEffectGroupAppendOutcomeKind::RejectedBarrierDependency
                | EffectGraphPreparedEffectGroupAppendOutcomeKind::RejectedFootprintCapacity
        ) {
            self.reset();
            return self.append_serial(footprints);
        }
        outcome
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub const fn is_noop(self) -> bool {
        self.member_count == 0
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

    fn record_first_member(
        &mut self,
        footprints: PreparedEffectGroupFootprintSet,
    ) {
        self.member_count = 1;
        self.store_last_footprints(footprints);
    }

    fn record_next_member(
        &mut self,
        footprints: PreparedEffectGroupFootprintSet,
    ) {
        self.member_count = self.member_count.saturating_add(1);
        self.store_last_footprints(footprints);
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
    use super::{EffectGraphPreparedEffectGroupAppendOutcomeKind, EffectGraphPreparedEffectGroupPlan};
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
}
