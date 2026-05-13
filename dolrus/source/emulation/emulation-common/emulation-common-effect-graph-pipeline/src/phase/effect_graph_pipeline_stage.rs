use crate::EffectGraphPipelinePartitioning;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum EffectGraphRepresentationFamily {
    CodeImage,
    InstructionFacts,
    FlowGraph,
    BehaviorRegions,
    ExecutionContracts,
    ExecutionPlans,
    PublishedPlanSet,
}

impl EffectGraphRepresentationFamily {
    pub const fn ordinal(self) -> u8 {
        match self {
            Self::CodeImage => 0,
            Self::InstructionFacts => 1,
            Self::FlowGraph => 2,
            Self::BehaviorRegions => 3,
            Self::ExecutionContracts => 4,
            Self::ExecutionPlans => 5,
            Self::PublishedPlanSet => 6,
        }
    }

    pub const fn is_immediate_successor_of(
        self,
        previous_family: Self,
    ) -> bool {
        self.ordinal() == previous_family.ordinal().saturating_add(1)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EffectGraphPipelineParallelism {
    Serial,
    Partitioned(EffectGraphPipelinePartitioning),
}

impl EffectGraphPipelineParallelism {
    pub const fn partitioned(partitioning: EffectGraphPipelinePartitioning) -> Self {
        Self::Partitioned(partitioning)
    }

    pub const fn partitioning(self) -> Option<EffectGraphPipelinePartitioning> {
        match self {
            Self::Serial => None,
            Self::Partitioned(partitioning) => Some(partitioning),
        }
    }

    pub fn should_run_parallel(
        self,
        item_count: usize,
    ) -> bool {
        match self {
            Self::Serial => false,
            Self::Partitioned(partitioning) => partitioning.should_run_parallel(item_count),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EffectGraphPipelineTransitionKind {
    Adjacent,
    TemporaryShortcut,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EffectGraphPipelineStageDescriptor {
    input_family: EffectGraphRepresentationFamily,
    output_family: EffectGraphRepresentationFamily,
    transition_kind: EffectGraphPipelineTransitionKind,
    parallelism: EffectGraphPipelineParallelism,
}

impl EffectGraphPipelineStageDescriptor {
    pub const fn new(
        input_family: EffectGraphRepresentationFamily,
        output_family: EffectGraphRepresentationFamily,
        parallelism: EffectGraphPipelineParallelism,
    ) -> Self {
        let transition_kind = if output_family.is_immediate_successor_of(input_family) {
            EffectGraphPipelineTransitionKind::Adjacent
        } else {
            EffectGraphPipelineTransitionKind::TemporaryShortcut
        };

        Self {
            input_family,
            output_family,
            transition_kind,
            parallelism,
        }
    }

    pub const fn input_family(self) -> EffectGraphRepresentationFamily {
        self.input_family
    }

    pub const fn output_family(self) -> EffectGraphRepresentationFamily {
        self.output_family
    }

    pub const fn transition_kind(self) -> EffectGraphPipelineTransitionKind {
        self.transition_kind
    }

    pub const fn is_adjacent_transition(self) -> bool {
        matches!(self.transition_kind, EffectGraphPipelineTransitionKind::Adjacent)
    }

    pub const fn parallelism(self) -> EffectGraphPipelineParallelism {
        self.parallelism
    }

    pub fn should_run_parallel(
        self,
        item_count: usize,
    ) -> bool {
        self.parallelism.should_run_parallel(item_count)
    }
}

#[cfg(test)]
mod tests {
    use super::{EffectGraphPipelineParallelism, EffectGraphPipelineStageDescriptor, EffectGraphPipelineTransitionKind, EffectGraphRepresentationFamily};
    use crate::EffectGraphPipelinePartitioning;

    #[test]
    fn adjacent_stage_descriptor_marks_immediate_transition() {
        let stage = EffectGraphPipelineStageDescriptor::new(
            EffectGraphRepresentationFamily::InstructionFacts,
            EffectGraphRepresentationFamily::FlowGraph,
            EffectGraphPipelineParallelism::Serial,
        );

        assert_eq!(stage.transition_kind(), EffectGraphPipelineTransitionKind::Adjacent);
        assert!(stage.is_adjacent_transition());
        assert!(!stage.should_run_parallel(4096));
    }

    #[test]
    fn execution_contracts_are_the_adjacent_safety_boundary_before_plans() {
        let contract_stage = EffectGraphPipelineStageDescriptor::new(
            EffectGraphRepresentationFamily::BehaviorRegions,
            EffectGraphRepresentationFamily::ExecutionContracts,
            EffectGraphPipelineParallelism::Serial,
        );
        let plan_stage = EffectGraphPipelineStageDescriptor::new(
            EffectGraphRepresentationFamily::ExecutionContracts,
            EffectGraphRepresentationFamily::ExecutionPlans,
            EffectGraphPipelineParallelism::Serial,
        );

        assert_eq!(contract_stage.transition_kind(), EffectGraphPipelineTransitionKind::Adjacent);
        assert_eq!(plan_stage.transition_kind(), EffectGraphPipelineTransitionKind::Adjacent);
    }

    #[test]
    fn temporary_shortcut_stage_descriptor_keeps_architecture_debt_visible() {
        let stage = EffectGraphPipelineStageDescriptor::new(
            EffectGraphRepresentationFamily::FlowGraph,
            EffectGraphRepresentationFamily::PublishedPlanSet,
            EffectGraphPipelineParallelism::partitioned(EffectGraphPipelinePartitioning::new(4, 2)),
        );

        assert_eq!(stage.transition_kind(), EffectGraphPipelineTransitionKind::TemporaryShortcut);
        assert!(!stage.is_adjacent_transition());
        assert!(!stage.should_run_parallel(4));
        assert!(stage.should_run_parallel(5));
    }
}
