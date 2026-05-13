use crate::EffectGraphPreparedEffectGroupSnapshot;

pub const EFFECT_GRAPH_PREPARED_EFFECT_GROUP_BACKEND_CHOICE_KIND_COUNT: usize = 5;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EffectGraphPreparedEffectGroupBackendChoiceKind {
    #[default]
    Noop,
    SingleMember,
    SerialOrderedChain,
    ParallelCandidateRegion,
    MixedDependencyRegion,
}

impl EffectGraphPreparedEffectGroupBackendChoiceKind {
    pub const ALL: [Self; EFFECT_GRAPH_PREPARED_EFFECT_GROUP_BACKEND_CHOICE_KIND_COUNT] = [
        Self::Noop,
        Self::SingleMember,
        Self::SerialOrderedChain,
        Self::ParallelCandidateRegion,
        Self::MixedDependencyRegion,
    ];

    pub const fn count_index(self) -> usize {
        match self {
            Self::Noop => 0,
            Self::SingleMember => 1,
            Self::SerialOrderedChain => 2,
            Self::ParallelCandidateRegion => 3,
            Self::MixedDependencyRegion => 4,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Noop => "noop",
            Self::SingleMember => "single_member",
            Self::SerialOrderedChain => "serial_ordered_chain",
            Self::ParallelCandidateRegion => "parallel_candidate_region",
            Self::MixedDependencyRegion => "mixed_dependency_region",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphPreparedEffectGroupBackendChoice {
    kind: EffectGraphPreparedEffectGroupBackendChoiceKind,
    member_count: u8,
    parallel_candidate_transition_count: u16,
    ordered_dependency_transition_count: u16,
}

impl EffectGraphPreparedEffectGroupBackendChoice {
    pub fn from_snapshot(snapshot: EffectGraphPreparedEffectGroupSnapshot) -> Self {
        let member_count = snapshot.member_count();
        let parallel_candidate_transition_count = snapshot.parallel_candidate_transition_count();
        let ordered_dependency_transition_count = snapshot.ordered_dependency_transition_count();
        let kind = if member_count == 0 {
            EffectGraphPreparedEffectGroupBackendChoiceKind::Noop
        } else if member_count == 1 {
            EffectGraphPreparedEffectGroupBackendChoiceKind::SingleMember
        } else if parallel_candidate_transition_count != 0 && ordered_dependency_transition_count == 0 {
            EffectGraphPreparedEffectGroupBackendChoiceKind::ParallelCandidateRegion
        } else if ordered_dependency_transition_count != 0 && parallel_candidate_transition_count == 0 {
            EffectGraphPreparedEffectGroupBackendChoiceKind::SerialOrderedChain
        } else {
            EffectGraphPreparedEffectGroupBackendChoiceKind::MixedDependencyRegion
        };

        Self {
            kind,
            member_count,
            parallel_candidate_transition_count,
            ordered_dependency_transition_count,
        }
    }

    pub const fn kind(self) -> EffectGraphPreparedEffectGroupBackendChoiceKind {
        self.kind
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

    pub const fn is_parallel_candidate(self) -> bool {
        matches!(self.kind, EffectGraphPreparedEffectGroupBackendChoiceKind::ParallelCandidateRegion)
    }
}

#[cfg(test)]
mod tests {
    use super::{EffectGraphPreparedEffectGroupBackendChoice, EffectGraphPreparedEffectGroupBackendChoiceKind};
    use crate::{EffectGraphEffectFootprint, EffectGraphPreparedEffectGroupPlan};

    #[test]
    fn backend_choice_classifies_noop_snapshot() {
        let snapshot = EffectGraphPreparedEffectGroupPlan::default().snapshot();
        let choice = EffectGraphPreparedEffectGroupBackendChoice::from_snapshot(snapshot);

        assert_eq!(choice.kind(), EffectGraphPreparedEffectGroupBackendChoiceKind::Noop);
        assert_eq!(choice.member_count(), 0);
    }

    #[test]
    fn backend_choice_classifies_single_member_snapshot() {
        let mut group = EffectGraphPreparedEffectGroupPlan::default();
        group.append_serial(&[EffectGraphEffectFootprint::memory_write(0x0200_0000, 16)]);

        let choice = EffectGraphPreparedEffectGroupBackendChoice::from_snapshot(group.snapshot());

        assert_eq!(choice.kind(), EffectGraphPreparedEffectGroupBackendChoiceKind::SingleMember);
        assert_eq!(choice.member_count(), 1);
    }

    #[test]
    fn backend_choice_classifies_parallel_candidate_snapshot() {
        let mut group = EffectGraphPreparedEffectGroupPlan::default();
        group.append_serial(&[EffectGraphEffectFootprint::memory_write(0x0200_0000, 16)]);
        group.append_serial(&[EffectGraphEffectFootprint::memory_write(0x0200_0020, 16)]);

        let choice = EffectGraphPreparedEffectGroupBackendChoice::from_snapshot(group.snapshot());

        assert_eq!(choice.kind(), EffectGraphPreparedEffectGroupBackendChoiceKind::ParallelCandidateRegion);
        assert!(choice.is_parallel_candidate());
        assert_eq!(choice.parallel_candidate_transition_count(), 1);
        assert_eq!(choice.ordered_dependency_transition_count(), 0);
    }

    #[test]
    fn backend_choice_classifies_serial_ordered_snapshot() {
        let mut group = EffectGraphPreparedEffectGroupPlan::default();
        group.append_serial(&[EffectGraphEffectFootprint::memory_read(0x0200_0000, 16)]);
        group.append_serial(&[EffectGraphEffectFootprint::memory_write(0x0200_0008, 16)]);

        let choice = EffectGraphPreparedEffectGroupBackendChoice::from_snapshot(group.snapshot());

        assert_eq!(choice.kind(), EffectGraphPreparedEffectGroupBackendChoiceKind::SerialOrderedChain);
        assert_eq!(choice.parallel_candidate_transition_count(), 0);
        assert_eq!(choice.ordered_dependency_transition_count(), 1);
    }

    #[test]
    fn backend_choice_classifies_mixed_dependency_snapshot() {
        let mut group = EffectGraphPreparedEffectGroupPlan::default();
        group.append_serial(&[EffectGraphEffectFootprint::memory_write(0x0200_0000, 16)]);
        group.append_serial(&[EffectGraphEffectFootprint::memory_write(0x0200_0020, 16)]);
        group.append_serial(&[EffectGraphEffectFootprint::memory_read(0x0200_0020, 16)]);

        let choice = EffectGraphPreparedEffectGroupBackendChoice::from_snapshot(group.snapshot());

        assert_eq!(choice.kind(), EffectGraphPreparedEffectGroupBackendChoiceKind::MixedDependencyRegion);
        assert_eq!(choice.parallel_candidate_transition_count(), 1);
        assert_eq!(choice.ordered_dependency_transition_count(), 1);
    }
}
