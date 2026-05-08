#[path = "analysis/effect_graph_audit.rs"]
mod effect_graph_audit;
#[path = "analysis/effect_graph_builder.rs"]
mod effect_graph_builder;
#[path = "optimization/effect_graph_bulk_memory_plan.rs"]
mod effect_graph_bulk_memory_plan;
#[path = "ir/effect_graph_dependency.rs"]
mod effect_graph_dependency;
#[path = "contracts/effect_graph_executor_contract.rs"]
mod effect_graph_executor_contract;
#[path = "ir/effect_graph_instruction.rs"]
mod effect_graph_instruction;
#[path = "ir/effect_graph_prepared_summary_bundle.rs"]
mod effect_graph_prepared_summary_bundle;
#[path = "ir/effect_graph_region.rs"]
mod effect_graph_region;
#[path = "ir/effect_graph_snapshot.rs"]
mod effect_graph_snapshot;
#[path = "ir/effect_graph_summary_bundle.rs"]
mod effect_graph_summary_bundle;

pub use effect_graph_audit::EffectGraphAuditSummary;
pub use effect_graph_builder::{EffectGraphBlock, EffectGraphBuildReport, build_effect_graph_audit, build_effect_graph_audit_with_seed_addresses};
pub use effect_graph_bulk_memory_plan::{EffectGraphBulkMemoryGuardPlan, EffectGraphBulkMemoryPlan, EffectGraphBulkMemoryPlanKind, EffectGraphBulkMemoryPlans};
pub use effect_graph_dependency::{EffectGraphDependencyRange, EffectGraphDependencyRecord};
pub use effect_graph_executor_contract::{EffectGraphDenseMemoryExecutorContract, EffectGraphDenseMemoryExecutorContracts, EffectGraphDenseMemoryExecutorKind};
pub use effect_graph_instruction::{
    EffectGraphEdge, EffectGraphEdgeKind, EffectGraphInstructionClass, EffectGraphInstructionEdges, EffectGraphInstructionFacts, EffectGraphMemoryEffectKind,
    EffectGraphMemoryEffectLayout, EffectGraphMemoryEffectPattern, EffectGraphMemoryOperandShape, EffectInstructionSet,
};
pub use effect_graph_prepared_summary_bundle::EffectGraphPreparedSummaryBundle;
pub use effect_graph_region::{EffectGraphExecutableRegion, EffectGraphExecutableRegionMutability, EffectGraphNormalizedRegion, EffectGraphRegionIndex};
pub use effect_graph_snapshot::EffectGraphExecutionSnapshot;
pub use effect_graph_summary_bundle::{
    EffectGraphExecutableEffectBlockHandle, EffectGraphExecutableEffectBlockRecord, EffectGraphExecutableSpanEntryKind, EffectGraphExecutableSpanLoweringClass,
    EffectGraphExecutableSpanRecord, EffectGraphSummaryBundle, EffectGraphSummaryHandle, EffectGraphSummaryLookupRecord, EffectGraphSummaryRecord,
    EffectGraphSummaryStatus, build_effect_graph_summary_bundle_from_blocks,
};
