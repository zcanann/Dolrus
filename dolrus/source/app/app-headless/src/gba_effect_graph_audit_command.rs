use anyhow::{Context, Result, bail};
use emulation_common_effect_graph::EffectGraphAuditSummary;
use runtime_gba_session::{RuntimeGbaEffectGraphBundleStats, build_runtime_gba_effect_graph_startup_analysis};
use serde::Serialize;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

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
    const fn from_stats(stats: RuntimeGbaEffectGraphBundleStats) -> Self {
        Self {
            generation: stats.generation(),
            summary_count: stats.summary_count(),
            dependency_count: stats.dependency_count(),
            lookup_record_count: stats.lookup_record_count(),
            first_summary_usable: stats.first_summary_usable(),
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
    let startup_analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(audited_byte_count));
    let report = GbaEffectGraphAuditReport {
        rom_path: options.rom_path.display().to_string(),
        rom_byte_count: rom_bytes.len(),
        audited_byte_count,
        note: "Static linear ROM code-shape upper bound. Code/data separation, mode switching, and indirect targets require execution-seeded facts.",
        arm_linear: SerializableEffectGraphAuditSummary::from(startup_analysis.arm_linear_summary()),
        arm_linear_bundle: SerializableEffectGraphBundleSummary::from_stats(startup_analysis.arm_linear_bundle_stats()),
        thumb_linear: SerializableEffectGraphAuditSummary::from(startup_analysis.thumb_linear_summary()),
        thumb_linear_bundle: SerializableEffectGraphBundleSummary::from_stats(startup_analysis.thumb_linear_bundle_stats()),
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
