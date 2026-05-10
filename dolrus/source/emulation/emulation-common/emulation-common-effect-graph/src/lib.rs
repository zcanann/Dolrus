mod analysis;
mod contracts;
mod ir;
mod optimization;

pub use analysis::effect_graph_audit::EffectGraphAuditSummary;
pub use analysis::effect_graph_builder::{EffectGraphBlock, EffectGraphBuildReport, build_effect_graph_audit, build_effect_graph_audit_with_seed_addresses};
pub use contracts::effect_graph_effect_footprint_contract::{
    EffectGraphEffectBarrierKind, EffectGraphEffectFootprint, EffectGraphEffectFootprintAccess, EffectGraphEffectFootprintCompositionDecision,
    EffectGraphEffectFootprintCompositionDecisionKind, EffectGraphEffectFootprintDomain,
};
pub use contracts::effect_graph_executor_contract::{
    EffectGraphDenseMemoryExecutorContract, EffectGraphDenseMemoryExecutorContracts, EffectGraphDenseMemoryExecutorKind,
};
pub use contracts::effect_graph_prepared_execution_contract::{
    EffectGraphPreparedInlineDecision, EffectGraphPreparedInlineDecisionKind, EffectGraphPreparedInlineRejectionReason, EffectGraphPreparedVectorLaneKind,
    EffectGraphPreparedVectorLanePlan,
};
pub use ir::effect_graph_dependency::{EffectGraphDependencyRange, EffectGraphDependencyRecord};
pub use ir::effect_graph_instruction::{
    EffectGraphEdge, EffectGraphEdgeKind, EffectGraphInstructionClass, EffectGraphInstructionEdges, EffectGraphInstructionFacts, EffectGraphMemoryEffectKind,
    EffectGraphMemoryEffectLayout, EffectGraphMemoryEffectPattern, EffectGraphMemoryOperandShape, EffectInstructionSet,
};
pub use ir::effect_graph_prepared_entry::{
    EffectGraphPreparedEntryKey, EffectGraphPreparedExitContract, EffectGraphPreparedExitKind, EffectGraphPreparedMemoryEntryContract,
    EffectGraphPreparedMemoryEntryKind, EffectGraphPreparedRegisterEntryContract,
};
pub use ir::effect_graph_prepared_summary_bundle::EffectGraphPreparedSummaryBundle;
pub use ir::effect_graph_region::{EffectGraphExecutableRegion, EffectGraphExecutableRegionMutability, EffectGraphNormalizedRegion, EffectGraphRegionIndex};
pub use ir::effect_graph_snapshot::EffectGraphExecutionSnapshot;
pub use ir::effect_graph_summary_bundle::{
    EffectGraphExecutableEffectBlockHandle, EffectGraphExecutableEffectBlockRecord, EffectGraphExecutableSpanEntryKind, EffectGraphExecutableSpanLoweringClass,
    EffectGraphExecutableSpanRecord, EffectGraphSummaryBundle, EffectGraphSummaryHandle, EffectGraphSummaryLookupRecord, EffectGraphSummaryRecord,
    EffectGraphSummaryStatus, build_effect_graph_summary_bundle_from_blocks, build_effect_graph_summary_bundle_from_blocks_parallel,
};
pub use optimization::effect_graph_bulk_memory_plan::{
    EffectGraphBulkMemoryGuardPlan, EffectGraphBulkMemoryPlan, EffectGraphBulkMemoryPlanFootprints, EffectGraphBulkMemoryPlanKind, EffectGraphBulkMemoryPlans,
};
pub use optimization::effect_graph_prepared_effect_group_backend_choice::{
    EFFECT_GRAPH_PREPARED_EFFECT_GROUP_BACKEND_CHOICE_KIND_COUNT, EffectGraphPreparedEffectGroupBackendChoice, EffectGraphPreparedEffectGroupBackendChoiceKind,
};
pub use optimization::effect_graph_prepared_effect_group_plan::{
    EFFECT_GRAPH_PREPARED_EFFECT_GROUP_APPEND_OUTCOME_KIND_COUNT, EFFECT_GRAPH_PREPARED_EFFECT_GROUP_FOOTPRINT_CAPACITY,
    EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY, EffectGraphPreparedEffectGroupAppendOutcome, EffectGraphPreparedEffectGroupAppendOutcomeKind,
    EffectGraphPreparedEffectGroupAppendSummary, EffectGraphPreparedEffectGroupMemberPayloadKind, EffectGraphPreparedEffectGroupMemberPayloadRef,
    EffectGraphPreparedEffectGroupPlan, EffectGraphPreparedEffectGroupSnapshot,
};
