use anyhow::{Context, Result, bail};
use emulation_common_effect_graph::{
    EffectGraphAuditSummary, EffectGraphEdge, EffectGraphExecutableRegion, EffectGraphExecutableRegionMutability, EffectGraphExecutionSnapshot,
    EffectGraphInstructionClass, EffectGraphInstructionFacts, EffectGraphNormalizedRegion, EffectGraphSummaryBundle, EffectInstructionSet,
    build_effect_graph_audit, build_effect_graph_summary_bundle_from_blocks,
};
use serde::Serialize;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

const GBA_ROM_BASE_ADDRESS: u64 = 0x0800_0000;

#[derive(Clone, Debug)]
struct GbaEffectGraphAuditOptions {
    json_output_path: Option<PathBuf>,
    max_byte_count: Option<usize>,
    rom_path: PathBuf,
}

#[derive(Clone, Debug, Serialize)]
struct GbaEffectGraphAuditReport {
    rom_path: String,
    rom_byte_count: usize,
    audited_byte_count: usize,
    note: &'static str,
    arm_linear: SerializableEffectGraphAuditSummary,
    arm_linear_bundle: SerializableEffectGraphBundleSummary,
    thumb_linear: SerializableEffectGraphAuditSummary,
    thumb_linear_bundle: SerializableEffectGraphBundleSummary,
}

#[derive(Clone, Debug, Serialize)]
struct SerializableEffectGraphAuditSummary {
    instruction_count: usize,
    block_count: usize,
    routine_candidate_count: usize,
    call_like_edge_count: usize,
    return_like_terminal_count: usize,
    indirect_or_unknown_exit_count: usize,
    back_edge_count: usize,
    loop_candidate_count: usize,
    unknown_instruction_count: usize,
    system_instruction_count: usize,
    register_only_instruction_count: usize,
    memory_read_instruction_count: usize,
    memory_write_instruction_count: usize,
    block_memory_instruction_count: usize,
    memory_effect_block_count: usize,
    straight_line_optimizable_block_count: usize,
    routine_optimizable_candidate_count: usize,
}

#[derive(Clone, Debug, Serialize)]
struct SerializableEffectGraphBundleSummary {
    generation: u64,
    summary_count: usize,
    dependency_count: usize,
    lookup_record_count: usize,
    first_summary_usable: bool,
}

impl SerializableEffectGraphBundleSummary {
    fn from_bundle(
        bundle: &EffectGraphSummaryBundle,
        execution_snapshot: &EffectGraphExecutionSnapshot<'_>,
    ) -> Self {
        let first_summary_usable = bundle
            .summaries()
            .first()
            .is_some_and(|summary| bundle.summary_is_usable_for_entry(summary.entry_address(), summary.instruction_set(), execution_snapshot));
        Self {
            generation: bundle.generation(),
            summary_count: bundle.summaries().len(),
            dependency_count: bundle.dependencies().len(),
            lookup_record_count: bundle.lookup_records().len(),
            first_summary_usable,
        }
    }
}

impl From<&EffectGraphAuditSummary> for SerializableEffectGraphAuditSummary {
    fn from(summary: &EffectGraphAuditSummary) -> Self {
        Self {
            instruction_count: summary.instruction_count(),
            block_count: summary.block_count(),
            routine_candidate_count: summary.routine_candidate_count(),
            call_like_edge_count: summary.call_like_edge_count(),
            return_like_terminal_count: summary.return_like_terminal_count(),
            indirect_or_unknown_exit_count: summary.indirect_or_unknown_exit_count(),
            back_edge_count: summary.back_edge_count(),
            loop_candidate_count: summary.loop_candidate_count(),
            unknown_instruction_count: summary.unknown_instruction_count(),
            system_instruction_count: summary.system_instruction_count(),
            register_only_instruction_count: summary.register_only_instruction_count(),
            memory_read_instruction_count: summary.memory_read_instruction_count(),
            memory_write_instruction_count: summary.memory_write_instruction_count(),
            block_memory_instruction_count: summary.block_memory_instruction_count(),
            memory_effect_block_count: summary.memory_effect_block_count(),
            straight_line_optimizable_block_count: summary.straight_line_optimizable_block_count(),
            routine_optimizable_candidate_count: summary.routine_optimizable_candidate_count(),
        }
    }
}

pub fn run_gba_effect_graph_audit_command(arguments: impl IntoIterator<Item = String>) -> Result<()> {
    let options = parse_gba_effect_graph_audit_options(arguments)?;
    let rom_bytes = fs::read(&options.rom_path).with_context(|| format!("Failed to read ROM bytes from {}", options.rom_path.display()))?;
    let audited_byte_count = options
        .max_byte_count
        .unwrap_or(rom_bytes.len())
        .min(rom_bytes.len());
    let audited_bytes = &rom_bytes[..audited_byte_count];
    let execution_snapshot = EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
        EffectGraphNormalizedRegion::new(GBA_ROM_BASE_ADDRESS, audited_byte_count as u64),
        audited_bytes,
        EffectGraphExecutableRegionMutability::Immutable,
        0,
    )]);
    let (_region_index, rom_region) = execution_snapshot
        .region_containing_address(GBA_ROM_BASE_ADDRESS)
        .context("GBA ROM audit snapshot did not contain the ROM base address.")?;

    let arm_report = build_effect_graph_audit(collect_arm_linear_instruction_facts(rom_region));
    let thumb_report = build_effect_graph_audit(collect_thumb_linear_instruction_facts(rom_region));
    let arm_bundle = build_effect_graph_summary_bundle_from_blocks(&execution_snapshot, &arm_report, EffectInstructionSet::ARM7TDMI_ARM, 1);
    let thumb_bundle = build_effect_graph_summary_bundle_from_blocks(&execution_snapshot, &thumb_report, EffectInstructionSet::ARM7TDMI_THUMB, 1);
    let report = GbaEffectGraphAuditReport {
        rom_path: options.rom_path.display().to_string(),
        rom_byte_count: rom_bytes.len(),
        audited_byte_count,
        note: "Static linear ROM code-shape upper bound. Code/data separation, mode switching, and indirect targets require execution-seeded facts.",
        arm_linear: SerializableEffectGraphAuditSummary::from(arm_report.summary()),
        arm_linear_bundle: SerializableEffectGraphBundleSummary::from_bundle(&arm_bundle, &execution_snapshot),
        thumb_linear: SerializableEffectGraphAuditSummary::from(thumb_report.summary()),
        thumb_linear_bundle: SerializableEffectGraphBundleSummary::from_bundle(&thumb_bundle, &execution_snapshot),
    };

    print_gba_effect_graph_audit_report(&report);
    if let Some(json_output_path) = &options.json_output_path {
        write_json_report(json_output_path, &report)?;
    }

    Ok(())
}

fn parse_gba_effect_graph_audit_options(arguments: impl IntoIterator<Item = String>) -> Result<GbaEffectGraphAuditOptions> {
    let mut json_output_path = None;
    let mut max_byte_count = None;
    let mut rom_path = None;

    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--rom" => {
                rom_path = Some(PathBuf::from(arguments.next().context("Missing ROM path after --rom.")?));
            }
            "--max-bytes" => {
                max_byte_count = Some(parse_usize_argument(
                    &arguments
                        .next()
                        .context("Missing byte count after --max-bytes.")?,
                    "--max-bytes",
                )?);
            }
            "--json-out" => {
                json_output_path = Some(PathBuf::from(
                    arguments
                        .next()
                        .context("Missing output path after --json-out.")?,
                ));
            }
            "--help" | "-h" => {
                println!("{}", gba_effect_graph_audit_usage_text());
                std::process::exit(0);
            }
            other => bail!("Unsupported gba-effect-graph-audit argument: {other}\n{}", gba_effect_graph_audit_usage_text()),
        }
    }

    Ok(GbaEffectGraphAuditOptions {
        json_output_path,
        max_byte_count,
        rom_path: rom_path.context("Missing required --rom <path>.")?,
    })
}

fn collect_arm_linear_instruction_facts(rom_region: EffectGraphExecutableRegion<'_>) -> Vec<EffectGraphInstructionFacts> {
    let rom_bytes = rom_region.current_values();
    let aligned_byte_count = rom_bytes.len() & !3;
    let mut facts = Vec::with_capacity(aligned_byte_count / 4);
    let mut offset = 0usize;
    while offset < aligned_byte_count {
        let opcode = u32::from_le_bytes([
            rom_bytes[offset],
            rom_bytes[offset + 1],
            rom_bytes[offset + 2],
            rom_bytes[offset + 3],
        ]);
        let address = rom_region.base_address() + offset as u64;
        facts.push(classify_arm_instruction(address, opcode));
        offset += 4;
    }

    facts
}

fn collect_thumb_linear_instruction_facts(rom_region: EffectGraphExecutableRegion<'_>) -> Vec<EffectGraphInstructionFacts> {
    let rom_bytes = rom_region.current_values();
    let aligned_byte_count = rom_bytes.len() & !1;
    let mut facts = Vec::with_capacity(aligned_byte_count / 2);
    let mut offset = 0usize;
    while offset < aligned_byte_count {
        let opcode = u16::from_le_bytes([rom_bytes[offset], rom_bytes[offset + 1]]);
        let address = rom_region.base_address() + offset as u64;
        facts.push(classify_thumb_instruction(address, opcode));
        offset += 2;
    }

    facts
}

fn classify_arm_instruction(
    address: u64,
    opcode: u32,
) -> EffectGraphInstructionFacts {
    let fallthrough = Some(address + 4);
    if opcode & 0x0FFF_FFF0 == 0x012F_FF10 {
        let register_index = opcode & 0xF;
        let (class, edge) = if register_index == 14 {
            (EffectGraphInstructionClass::Return, EffectGraphEdge::return_edge())
        } else {
            (EffectGraphInstructionClass::Branch, EffectGraphEdge::indirect_branch())
        };
        return arm_instruction(address, class, None, vec![edge]);
    }

    if opcode & 0x0F00_0000 == 0x0F00_0000 {
        return arm_instruction(address, EffectGraphInstructionClass::System, None, vec![EffectGraphEdge::trap()]);
    }

    if opcode & 0x0E00_0000 == 0x0A00_0000 {
        let target_address = arm_branch_target(address, opcode);
        let is_link = opcode & (1 << 24) != 0;
        let is_unconditional = opcode >> 28 == 0xE;
        if is_link {
            return arm_instruction(
                address,
                EffectGraphInstructionClass::Call,
                fallthrough,
                vec![
                    EffectGraphEdge::call(Some(target_address)),
                    EffectGraphEdge::fallthrough(address + 4),
                ],
            );
        }
        if is_unconditional {
            return arm_instruction(
                address,
                EffectGraphInstructionClass::Branch,
                None,
                vec![EffectGraphEdge::branch(target_address)],
            );
        }
        return arm_instruction(
            address,
            EffectGraphInstructionClass::Branch,
            fallthrough,
            vec![
                EffectGraphEdge::conditional_branch(target_address),
                EffectGraphEdge::fallthrough(address + 4),
            ],
        );
    }

    if opcode & 0x0E00_0000 == 0x0800_0000 {
        let loads_pc = opcode & (1 << 20) != 0 && opcode & (1 << 15) != 0;
        let mut edges = Vec::new();
        if loads_pc {
            edges.push(EffectGraphEdge::indirect_branch());
        }
        return arm_instruction(
            address,
            if loads_pc {
                EffectGraphInstructionClass::Branch
            } else {
                EffectGraphInstructionClass::BlockMemory
            },
            (!loads_pc).then_some(address + 4),
            edges,
        );
    }

    if opcode & 0x0C00_0000 == 0x0400_0000 {
        let loads_pc = opcode & (1 << 20) != 0 && ((opcode >> 12) & 0xF) == 15;
        let mut edges = Vec::new();
        if loads_pc {
            edges.push(EffectGraphEdge::indirect_branch());
        }
        return arm_instruction(
            address,
            if loads_pc {
                EffectGraphInstructionClass::Branch
            } else if opcode & (1 << 20) != 0 {
                EffectGraphInstructionClass::MemoryRead
            } else {
                EffectGraphInstructionClass::MemoryWrite
            },
            (!loads_pc).then_some(address + 4),
            edges,
        );
    }

    if arm_data_processing_writes_pc(opcode) {
        return arm_instruction(address, EffectGraphInstructionClass::Branch, None, vec![EffectGraphEdge::indirect_branch()]);
    }

    arm_instruction(address, EffectGraphInstructionClass::RegisterOnly, fallthrough, Vec::new())
}

fn classify_thumb_instruction(
    address: u64,
    opcode: u16,
) -> EffectGraphInstructionFacts {
    let fallthrough = Some(address + 2);
    if opcode & 0xFF00 == 0xDF00 || opcode & 0xFF00 == 0xDE00 || opcode & 0xF800 == 0xE800 {
        return thumb_instruction(address, EffectGraphInstructionClass::System, None, vec![EffectGraphEdge::trap()]);
    }

    if opcode & 0xF000 == 0xD000 && opcode & 0x0F00 != 0x0F00 {
        let target_address = thumb_conditional_branch_target(address, opcode);
        return thumb_instruction(
            address,
            EffectGraphInstructionClass::Branch,
            fallthrough,
            vec![
                EffectGraphEdge::conditional_branch(target_address),
                EffectGraphEdge::fallthrough(address + 2),
            ],
        );
    }

    if opcode & 0xF800 == 0xE000 {
        return thumb_instruction(
            address,
            EffectGraphInstructionClass::Branch,
            None,
            vec![EffectGraphEdge::branch(thumb_unconditional_branch_target(
                address, opcode,
            ))],
        );
    }

    if opcode & 0xF800 == 0xF000 || opcode & 0xF800 == 0xF800 {
        return thumb_instruction(address, EffectGraphInstructionClass::Call, fallthrough, vec![EffectGraphEdge::call(None)]);
    }

    if opcode & 0xFF87 == 0x4700 {
        let register_index = (opcode >> 3) & 0xF;
        let (class, edge) = if register_index == 14 {
            (EffectGraphInstructionClass::Return, EffectGraphEdge::return_edge())
        } else {
            (EffectGraphInstructionClass::Branch, EffectGraphEdge::indirect_branch())
        };
        return thumb_instruction(address, class, None, vec![edge]);
    }

    if opcode & 0xFF00 == 0xBD00 {
        return thumb_instruction(address, EffectGraphInstructionClass::Return, None, vec![EffectGraphEdge::return_edge()]);
    }

    if opcode & 0xF000 == 0xC000 || opcode & 0xF600 == 0xB400 {
        return thumb_instruction(address, EffectGraphInstructionClass::BlockMemory, fallthrough, Vec::new());
    }

    if opcode & 0xF800 == 0x4800
        || opcode & 0xF200 == 0x5000
        || opcode & 0xF200 == 0x5200
        || opcode & 0xE000 == 0x6000
        || opcode & 0xF000 == 0x8000
        || opcode & 0xF000 == 0x9000
    {
        let class = if thumb_load_store_is_load(opcode) {
            EffectGraphInstructionClass::MemoryRead
        } else {
            EffectGraphInstructionClass::MemoryWrite
        };
        return thumb_instruction(address, class, fallthrough, Vec::new());
    }

    thumb_instruction(address, EffectGraphInstructionClass::RegisterOnly, fallthrough, Vec::new())
}

fn arm_instruction(
    address: u64,
    class: EffectGraphInstructionClass,
    fallthrough: Option<u64>,
    edges: Vec<EffectGraphEdge>,
) -> EffectGraphInstructionFacts {
    EffectGraphInstructionFacts::new(address, 4, EffectInstructionSet::ARM7TDMI_ARM, class, fallthrough, edges)
}

fn thumb_instruction(
    address: u64,
    class: EffectGraphInstructionClass,
    fallthrough: Option<u64>,
    edges: Vec<EffectGraphEdge>,
) -> EffectGraphInstructionFacts {
    EffectGraphInstructionFacts::new(address, 2, EffectInstructionSet::ARM7TDMI_THUMB, class, fallthrough, edges)
}

fn arm_branch_target(
    address: u64,
    opcode: u32,
) -> u64 {
    let signed_offset = ((opcode & 0x00FF_FFFF) as i32) << 8 >> 6;
    address
        .wrapping_add(8)
        .wrapping_add(signed_offset as i64 as u64)
}

fn thumb_conditional_branch_target(
    address: u64,
    opcode: u16,
) -> u64 {
    let signed_offset = ((opcode & 0x00FF) as i8 as i16 as i64) << 1;
    address.wrapping_add(4).wrapping_add(signed_offset as u64)
}

fn thumb_unconditional_branch_target(
    address: u64,
    opcode: u16,
) -> u64 {
    let signed_offset = ((opcode & 0x07FF) as i16) << 5 >> 4;
    address
        .wrapping_add(4)
        .wrapping_add(signed_offset as i64 as u64)
}

fn arm_data_processing_writes_pc(opcode: u32) -> bool {
    let is_data_processing = opcode & 0x0C00_0000 == 0;
    is_data_processing && ((opcode >> 12) & 0xF) == 15
}

fn thumb_load_store_is_load(opcode: u16) -> bool {
    if opcode & 0xF800 == 0x4800 {
        return true;
    }
    if opcode & 0xF000 == 0x9000 {
        return opcode & 0x0800 != 0;
    }
    opcode & 0x0800 != 0
}

fn print_gba_effect_graph_audit_report(report: &GbaEffectGraphAuditReport) {
    println!("GBA effect graph audit: {}", report.rom_path);
    println!("ROM bytes: {} audited bytes: {}", report.rom_byte_count, report.audited_byte_count);
    println!("Note: {}", report.note);
    print_summary("ARM linear", &report.arm_linear);
    print_bundle_summary("ARM linear bundle", &report.arm_linear_bundle);
    print_summary("Thumb linear", &report.thumb_linear);
    print_bundle_summary("Thumb linear bundle", &report.thumb_linear_bundle);
}

fn print_summary(
    label: &str,
    summary: &SerializableEffectGraphAuditSummary,
) {
    println!(
        "{}: instructions={} blocks={} routines={} loops={} calls={} returns={} indirect_or_unknown={} straight_blocks={} routine_candidates={} reg={} mem_r={} mem_w={} block_mem={} unknown={} system={}",
        label,
        summary.instruction_count,
        summary.block_count,
        summary.routine_candidate_count,
        summary.loop_candidate_count,
        summary.call_like_edge_count,
        summary.return_like_terminal_count,
        summary.indirect_or_unknown_exit_count,
        summary.straight_line_optimizable_block_count,
        summary.routine_optimizable_candidate_count,
        summary.register_only_instruction_count,
        summary.memory_read_instruction_count,
        summary.memory_write_instruction_count,
        summary.block_memory_instruction_count,
        summary.unknown_instruction_count,
        summary.system_instruction_count,
    );
}

fn print_bundle_summary(
    label: &str,
    summary: &SerializableEffectGraphBundleSummary,
) {
    println!(
        "{}: generation={} summaries={} dependencies={} lookup_records={} first_summary_usable={}",
        label, summary.generation, summary.summary_count, summary.dependency_count, summary.lookup_record_count, summary.first_summary_usable
    );
}

fn write_json_report(
    output_path: &Path,
    report: &GbaEffectGraphAuditReport,
) -> Result<()> {
    if let Some(parent_directory) = output_path
        .parent()
        .filter(|parent_directory| !parent_directory.as_os_str().is_empty())
    {
        fs::create_dir_all(parent_directory).with_context(|| format!("Failed to create report directory {}", parent_directory.display()))?;
    }

    let mut output_file = fs::File::create(output_path).with_context(|| format!("Failed to create report file {}", output_path.display()))?;
    let json_bytes = serde_json::to_vec_pretty(report).context("Failed to serialize effect graph audit report.")?;
    output_file
        .write_all(&json_bytes)
        .with_context(|| format!("Failed to write effect graph audit report {}", output_path.display()))?;
    println!("Wrote GBA effect graph audit report to {}", output_path.display());
    Ok(())
}

fn parse_usize_argument(
    raw_value: &str,
    argument_name: &str,
) -> Result<usize> {
    raw_value
        .parse::<usize>()
        .with_context(|| format!("Failed to parse {argument_name} value '{raw_value}' as an unsigned integer."))
}

fn gba_effect_graph_audit_usage_text() -> &'static str {
    "Usage: app-headless gba-effect-graph-audit --rom <path> [--max-bytes <count>] [--json-out <path>]"
}

#[cfg(test)]
mod tests {
    use super::{classify_arm_instruction, classify_thumb_instruction};
    use emulation_common_effect_graph::EffectGraphInstructionClass;

    #[test]
    fn arm_branch_opcode_emits_branch_edge() {
        let instruction = classify_arm_instruction(0x0800_0000, 0xEA00_0001);

        assert_eq!(instruction.class(), EffectGraphInstructionClass::Branch);
        assert_eq!(instruction.edges().len(), 1);
        assert_eq!(instruction.edges()[0].target_address(), Some(0x0800_000C));
    }

    #[test]
    fn thumb_conditional_back_branch_emits_loop_shape() {
        let instruction = classify_thumb_instruction(0x0800_0004, 0xD1FC);

        assert_eq!(instruction.class(), EffectGraphInstructionClass::Branch);
        assert_eq!(instruction.edges().len(), 2);
        assert_eq!(instruction.edges()[0].target_address(), Some(0x0800_0000));
    }
}
