use super::gba_effect_graph_summary_partitioning;
use emulation_common_effect_graph_pipeline::{EffectGraphBuildReport, build_effect_graph_summary_bundle_from_blocks_with_partitioning};
use emulation_common_effect_graph_representations::{EffectGraphExecutionSnapshot, EffectGraphSummaryBundle, EffectInstructionSet};

pub(super) fn build_summary_bundles(
    execution_snapshot: &EffectGraphExecutionSnapshot<'_>,
    arm_report: &EffectGraphBuildReport,
    thumb_report: &EffectGraphBuildReport,
    generation: u64,
) -> (EffectGraphSummaryBundle, EffectGraphSummaryBundle) {
    let partitioning = gba_effect_graph_summary_partitioning();
    rayon::join(
        || {
            build_effect_graph_summary_bundle_from_blocks_with_partitioning(
                execution_snapshot,
                arm_report,
                EffectInstructionSet::ARM7TDMI_ARM,
                generation,
                partitioning,
            )
        },
        || {
            build_effect_graph_summary_bundle_from_blocks_with_partitioning(
                execution_snapshot,
                thumb_report,
                EffectInstructionSet::ARM7TDMI_THUMB,
                generation,
                partitioning,
            )
        },
    )
}
