use super::RuntimeGbaEffectGraphStartupBuildScratch;
use super::runtime_gba_effect_graph_startup_instruction_facts::collect_parallel_instruction_fact_sets_into_scratch;
use emulation_common_effect_graph_pipeline::{EffectGraphBuildReport, build_effect_graph_audit_from_instruction_fact_scratch_with_seed_addresses_and_scratch};
use emulation_common_effect_graph_representations::EffectGraphExecutableRegion;

pub(super) fn build_linear_audit_reports(
    rom_region: EffectGraphExecutableRegion<'_>,
    arm_seed_block_start_addresses: &[u64],
    thumb_seed_block_start_addresses: &[u64],
    build_scratch: &mut RuntimeGbaEffectGraphStartupBuildScratch,
) -> (EffectGraphBuildReport, EffectGraphBuildReport) {
    build_scratch.ranges.reset_linear(rom_region);
    collect_parallel_instruction_fact_sets_into_scratch(rom_region, &build_scratch.ranges, false, &mut build_scratch.instruction_facts);
    let arm_instruction_facts = &mut build_scratch.instruction_facts.arm_facts;
    let thumb_instruction_facts = &mut build_scratch.instruction_facts.thumb_facts;
    let arm_audit_scratch = &mut build_scratch.arm_audit;
    let thumb_audit_scratch = &mut build_scratch.thumb_audit;
    rayon::join(
        || {
            build_effect_graph_audit_from_instruction_fact_scratch_with_seed_addresses_and_scratch(
                arm_instruction_facts,
                arm_seed_block_start_addresses,
                arm_audit_scratch,
            )
        },
        || {
            build_effect_graph_audit_from_instruction_fact_scratch_with_seed_addresses_and_scratch(
                thumb_instruction_facts,
                thumb_seed_block_start_addresses,
                thumb_audit_scratch,
            )
        },
    )
}

pub(super) fn build_seeded_audit_reports(
    rom_region: EffectGraphExecutableRegion<'_>,
    arm_seed_block_start_addresses: &[u64],
    thumb_seed_block_start_addresses: &[u64],
    build_scratch: &mut RuntimeGbaEffectGraphStartupBuildScratch,
) -> (EffectGraphBuildReport, EffectGraphBuildReport) {
    build_scratch
        .ranges
        .reset_seeded(rom_region, arm_seed_block_start_addresses, thumb_seed_block_start_addresses);
    collect_parallel_instruction_fact_sets_into_scratch(rom_region, &build_scratch.ranges, true, &mut build_scratch.instruction_facts);
    let arm_instruction_facts = &mut build_scratch.instruction_facts.arm_facts;
    let thumb_instruction_facts = &mut build_scratch.instruction_facts.thumb_facts;
    let arm_audit_scratch = &mut build_scratch.arm_audit;
    let thumb_audit_scratch = &mut build_scratch.thumb_audit;
    rayon::join(
        || {
            build_effect_graph_audit_from_instruction_fact_scratch_with_seed_addresses_and_scratch(
                arm_instruction_facts,
                arm_seed_block_start_addresses,
                arm_audit_scratch,
            )
        },
        || {
            build_effect_graph_audit_from_instruction_fact_scratch_with_seed_addresses_and_scratch(
                thumb_instruction_facts,
                thumb_seed_block_start_addresses,
                thumb_audit_scratch,
            )
        },
    )
}
