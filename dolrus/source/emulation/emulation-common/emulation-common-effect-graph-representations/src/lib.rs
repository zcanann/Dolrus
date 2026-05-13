mod code_image;
mod execution_plans;
mod flow_graph;
mod instruction_facts;
mod proofed_regions;
mod published_plan_set;

pub use code_image::effect_graph_region::{
    EffectGraphExecutableRegion, EffectGraphExecutableRegionMutability, EffectGraphNormalizedRegion, EffectGraphRegionIndex,
};
pub use code_image::effect_graph_snapshot::EffectGraphExecutionSnapshot;
pub use execution_plans::effect_graph_bulk_memory_guard_plan::EffectGraphBulkMemoryGuardPlan;
pub use execution_plans::effect_graph_bulk_memory_plan::EffectGraphBulkMemoryPlans;
pub use execution_plans::effect_graph_bulk_memory_plan_footprints::EffectGraphBulkMemoryPlanFootprints;
pub use execution_plans::effect_graph_bulk_memory_plan_record::{EffectGraphBulkMemoryPlan, EffectGraphBulkMemoryPlanKind};
pub use execution_plans::effect_graph_dense_memory_executor_contract::EffectGraphDenseMemoryExecutorContract;
pub use execution_plans::effect_graph_dense_memory_executor_contracts::EffectGraphDenseMemoryExecutorContracts;
pub use execution_plans::effect_graph_dense_memory_executor_kind::EffectGraphDenseMemoryExecutorKind;
pub use execution_plans::effect_graph_prepared_effect_group_backend_choice::{
    EFFECT_GRAPH_PREPARED_EFFECT_GROUP_BACKEND_CHOICE_KIND_COUNT, EffectGraphPreparedEffectGroupBackendChoice, EffectGraphPreparedEffectGroupBackendChoiceKind,
};
pub use execution_plans::effect_graph_prepared_effect_group_plan::{
    EFFECT_GRAPH_PREPARED_EFFECT_GROUP_APPEND_OUTCOME_KIND_COUNT, EFFECT_GRAPH_PREPARED_EFFECT_GROUP_FOOTPRINT_CAPACITY,
    EFFECT_GRAPH_PREPARED_EFFECT_GROUP_MEMBER_CAPACITY, EffectGraphPreparedEffectGroupAppendOutcome, EffectGraphPreparedEffectGroupAppendOutcomeKind,
    EffectGraphPreparedEffectGroupAppendSummary, EffectGraphPreparedEffectGroupMemberPayloadKind, EffectGraphPreparedEffectGroupMemberPayloadRef,
    EffectGraphPreparedEffectGroupPlan, EffectGraphPreparedEffectGroupSnapshot,
};
pub use execution_plans::effect_graph_prepared_execution_contract::{
    EffectGraphPreparedInlineDecision, EffectGraphPreparedInlineDecisionKind, EffectGraphPreparedInlineRejectionReason, EffectGraphPreparedVectorLaneKind,
    EffectGraphPreparedVectorLanePlan,
};
pub use flow_graph::effect_graph_audit_summary::EffectGraphAuditSummary;
pub use flow_graph::effect_graph_flow_graph::{EffectGraphBlock, EffectGraphBuildReport};
pub use instruction_facts::effect_graph_instruction::{
    EffectGraphEdge, EffectGraphEdgeKind, EffectGraphInstructionClass, EffectGraphInstructionEdges, EffectGraphInstructionFacts, EffectGraphMemoryEffectKind,
    EffectGraphMemoryEffectLayout, EffectGraphMemoryEffectPattern, EffectGraphMemoryOperandShape, EffectInstructionSet,
};
pub use proofed_regions::effect_graph_dependency::{EffectGraphDependencyRange, EffectGraphDependencyRecord};
pub use proofed_regions::effect_graph_effect_footprint_contract::{
    EffectGraphEffectBarrierKind, EffectGraphEffectFootprint, EffectGraphEffectFootprintAccess, EffectGraphEffectFootprintCompositionDecision,
    EffectGraphEffectFootprintCompositionDecisionKind, EffectGraphEffectFootprintDomain,
};
pub use published_plan_set::effect_graph_executable_span::{
    EffectGraphExecutableEffectBlockRecord, EffectGraphExecutableSpanEntryKind, EffectGraphExecutableSpanLoweringClass, EffectGraphExecutableSpanRecord,
};
pub use published_plan_set::effect_graph_prepared_entry::{
    EffectGraphPreparedEntryKey, EffectGraphPreparedExitContract, EffectGraphPreparedExitKind, EffectGraphPreparedMemoryEntryContract,
    EffectGraphPreparedMemoryEntryKind, EffectGraphPreparedRegisterEntryContract,
};
pub use published_plan_set::effect_graph_prepared_summary_bundle::EffectGraphPreparedSummaryBundle;
pub use published_plan_set::effect_graph_summary_bundle::EffectGraphSummaryBundle;
pub use published_plan_set::effect_graph_summary_bundle_indexes::EffectGraphSummaryBundleIndexes;
pub use published_plan_set::effect_graph_summary_handle::{EffectGraphExecutableEffectBlockHandle, EffectGraphSummaryHandle};
pub use published_plan_set::effect_graph_summary_lookup_record::EffectGraphSummaryLookupRecord;
pub use published_plan_set::effect_graph_summary_record::{EffectGraphSummaryRecord, EffectGraphSummaryStatus};
