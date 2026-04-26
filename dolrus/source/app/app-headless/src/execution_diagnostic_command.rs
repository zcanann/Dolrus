use crate::boot_smoke_frame_analysis::{BootSmokeFrameFingerprint, fingerprint_visible_frame};
use anyhow::{Context, Result, bail};
use emulation_gba_input::GbaKey;
use emulation_gba_loader::{GbaProgramLoadRequest, GbaProgramLoader};
use emulation_gba_machine::{GbaMachineExecutionDiagnosticReport, GbaMachineRuntimeState, GbaMachineStepOutcome};
use std::{
    collections::HashSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

const DEFAULT_TARGET_FRAME_COUNT: u64 = 1200;
const DEFAULT_STEP_CYCLE_COUNT: u32 = 4096;
const GBA_CPU_CYCLES_PER_SECOND: u64 = 16_777_216;
const DEFAULT_TAP_PRESS_MILLISECONDS: u64 = 120;
const DEFAULT_TAP_RELEASE_MILLISECONDS: u64 = 240;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ExecutionDiagnosticScenario {
    Idle,
    TapA,
    TapAStart,
    TapAStartCombo,
}

impl ExecutionDiagnosticScenario {
    fn from_str(value: &str) -> Result<Self> {
        match value {
            "idle" => Ok(Self::Idle),
            "tap-a" => Ok(Self::TapA),
            "advance" | "tap-a-start" => Ok(Self::TapAStart),
            "a-start" | "z-start" | "tap-a-start-combo" => Ok(Self::TapAStartCombo),
            _ => bail!("Unsupported gba-exec-diagnostic scenario: {value}"),
        }
    }

    fn pressed_keys_mask(
        self,
        elapsed_cycles: u64,
    ) -> u16 {
        match self {
            Self::Idle => 0,
            Self::TapA => {
                let elapsed_milliseconds = elapsed_cycles.saturating_mul(1000) / GBA_CPU_CYCLES_PER_SECOND;
                let period_milliseconds = DEFAULT_TAP_PRESS_MILLISECONDS.saturating_add(DEFAULT_TAP_RELEASE_MILLISECONDS);
                if period_milliseconds == 0 {
                    return 0;
                }

                if elapsed_milliseconds % period_milliseconds < DEFAULT_TAP_PRESS_MILLISECONDS {
                    GbaKey::A.bit_mask()
                } else {
                    0
                }
            }
            Self::TapAStart => {
                let elapsed_milliseconds = elapsed_cycles.saturating_mul(1000) / GBA_CPU_CYCLES_PER_SECOND;
                let period_milliseconds = DEFAULT_TAP_PRESS_MILLISECONDS.saturating_add(DEFAULT_TAP_RELEASE_MILLISECONDS);
                if period_milliseconds == 0 {
                    return 0;
                }

                let elapsed_period_milliseconds = elapsed_milliseconds % period_milliseconds;
                if elapsed_period_milliseconds >= DEFAULT_TAP_PRESS_MILLISECONDS {
                    return 0;
                }

                let tap_index = elapsed_milliseconds / period_milliseconds;
                if tap_index % 2 == 0 { GbaKey::A.bit_mask() } else { GbaKey::Start.bit_mask() }
            }
            Self::TapAStartCombo => {
                let elapsed_milliseconds = elapsed_cycles.saturating_mul(1000) / GBA_CPU_CYCLES_PER_SECOND;
                let period_milliseconds = DEFAULT_TAP_PRESS_MILLISECONDS.saturating_add(DEFAULT_TAP_RELEASE_MILLISECONDS);
                if period_milliseconds == 0 {
                    return 0;
                }

                if elapsed_milliseconds % period_milliseconds < DEFAULT_TAP_PRESS_MILLISECONDS {
                    GbaKey::A.bit_mask() | GbaKey::Start.bit_mask()
                } else {
                    0
                }
            }
        }
    }
}

#[derive(Clone, Debug)]
struct ExecutionDiagnosticOptions {
    output_path: Option<PathBuf>,
    rom_path: PathBuf,
    scenario: ExecutionDiagnosticScenario,
    step_cycle_count: u32,
    target_frame_count: u64,
}

struct ExecutionDiagnosticRunReport {
    text: String,
    step_error_message: Option<String>,
}

pub fn run_execution_diagnostic_command(arguments: impl IntoIterator<Item = String>) -> Result<()> {
    let options = parse_execution_diagnostic_options(arguments)?;
    let report = run_execution_diagnostic(&options)?;
    if let Some(output_path) = &options.output_path {
        write_text_report(output_path, &report.text)?;
    } else {
        print!("{}", report.text);
    }

    ensure_execution_diagnostic_completed_without_step_error(&report)
}

fn ensure_execution_diagnostic_completed_without_step_error(report: &ExecutionDiagnosticRunReport) -> Result<()> {
    if let Some(step_error_message) = &report.step_error_message {
        bail!("GBA execution diagnostic hit a step error: {step_error_message}");
    }

    Ok(())
}

fn parse_execution_diagnostic_options(arguments: impl IntoIterator<Item = String>) -> Result<ExecutionDiagnosticOptions> {
    let mut output_path = None;
    let mut rom_path = None;
    let mut scenario = ExecutionDiagnosticScenario::Idle;
    let mut step_cycle_count = DEFAULT_STEP_CYCLE_COUNT;
    let mut target_frame_count = DEFAULT_TARGET_FRAME_COUNT;

    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--rom" => {
                rom_path = Some(PathBuf::from(arguments.next().context("Missing ROM path after --rom.")?));
            }
            "--frames" => {
                target_frame_count = parse_u64_argument(
                    &arguments
                        .next()
                        .context("Missing frame count after --frames.")?,
                    "--frames",
                )?;
            }
            "--scenario" => {
                scenario = ExecutionDiagnosticScenario::from_str(&arguments.next().context("Missing scenario after --scenario.")?)?;
            }
            "--step-cycles" => {
                step_cycle_count = parse_u32_argument(
                    &arguments
                        .next()
                        .context("Missing cycle count after --step-cycles.")?,
                    "--step-cycles",
                )?;
                if step_cycle_count == 0 {
                    bail!("--step-cycles must be greater than zero.");
                }
            }
            "--out" => {
                output_path = Some(PathBuf::from(arguments.next().context("Missing output path after --out.")?));
            }
            "--help" | "-h" => {
                println!("{}", execution_diagnostic_usage_text());
                std::process::exit(0);
            }
            other => bail!("Unsupported gba-exec-diagnostic argument: {other}\n{}", execution_diagnostic_usage_text()),
        }
    }

    Ok(ExecutionDiagnosticOptions {
        output_path,
        rom_path: rom_path.context("Missing required --rom <path>.")?,
        scenario,
        step_cycle_count,
        target_frame_count,
    })
}

fn run_execution_diagnostic(options: &ExecutionDiagnosticOptions) -> Result<ExecutionDiagnosticRunReport> {
    let rom_bytes = fs::read(&options.rom_path).with_context(|| format!("Failed to read ROM bytes from {}", options.rom_path.display()))?;
    let load_request = GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&rom_bytes);
    let (mut machine, load_report) = GbaProgramLoader::load_machine(load_request).context("Failed to load GBA machine.")?;
    machine.set_execution_diagnostics_enabled(true);

    let mut step_outcome = GbaMachineStepOutcome::default();
    let mut completed_frame_count = 0u64;
    let mut total_step_count = 0u64;
    let mut total_cycle_count = 0u64;
    let mut total_executed_instruction_count = 0u64;
    let mut unique_frame_fingerprints = HashSet::<BootSmokeFrameFingerprint>::new();
    let mut final_frame_fingerprint = None;
    let mut step_error_message = None;

    while completed_frame_count < options.target_frame_count {
        machine
            .set_pressed_keys(options.scenario.pressed_keys_mask(total_cycle_count))
            .context("Failed to update diagnostic input state.")?;

        if let Err(error) = machine.step_into(options.step_cycle_count, &mut step_outcome) {
            step_error_message = Some(error.message().to_string());
            break;
        }

        total_step_count = total_step_count.saturating_add(1);
        total_cycle_count = total_cycle_count.saturating_add(u64::from(options.step_cycle_count));
        total_executed_instruction_count = total_executed_instruction_count.saturating_add(u64::from(step_outcome.executed_arm7tdmi_instruction_count()));

        if step_outcome.completed_frame_handoff_count() == 0 {
            continue;
        }

        completed_frame_count = completed_frame_count.saturating_add(u64::from(step_outcome.completed_frame_handoff_count()));
        if let Some(completed_frame) = machine.completed_frame() {
            let fingerprint = fingerprint_visible_frame(completed_frame.visible_frame());
            unique_frame_fingerprints.insert(fingerprint);
            final_frame_fingerprint = Some(fingerprint);
        }
    }

    let runtime_state = machine
        .runtime_state()
        .context("Failed to read final GBA runtime state.")?;
    let diagnostic_report = machine.execution_diagnostic_report();

    let report_text = format_execution_diagnostic_report(
        options,
        &load_report,
        step_error_message.as_deref(),
        completed_frame_count,
        total_step_count,
        total_cycle_count,
        total_executed_instruction_count,
        unique_frame_fingerprints.len(),
        final_frame_fingerprint,
        runtime_state,
        diagnostic_report.as_ref(),
    );

    Ok(ExecutionDiagnosticRunReport {
        text: report_text,
        step_error_message,
    })
}

#[allow(clippy::too_many_arguments)]
fn format_execution_diagnostic_report(
    options: &ExecutionDiagnosticOptions,
    load_report: &emulation_gba_loader::GbaProgramLoadReport,
    step_error_message: Option<&str>,
    completed_frame_count: u64,
    total_step_count: u64,
    total_cycle_count: u64,
    total_executed_instruction_count: u64,
    unique_frame_fingerprint_count: usize,
    final_frame_fingerprint: Option<BootSmokeFrameFingerprint>,
    runtime_state: GbaMachineRuntimeState,
    diagnostic_report: Option<&GbaMachineExecutionDiagnosticReport>,
) -> String {
    let mut report = String::new();
    push_line(&mut report, "GBA execution diagnostic");
    push_line(&mut report, &format!("rom: {}", options.rom_path.display()));
    push_line(&mut report, &format!("boot_path: {:?}", load_report.boot_path()));
    push_line(&mut report, &format!("scenario: {}", scenario_label(options.scenario)));
    push_line(&mut report, &format!("target_frames: {}", options.target_frame_count));
    push_line(&mut report, &format!("completed_frames: {completed_frame_count}"));
    push_line(&mut report, &format!("step_cycles: {}", options.step_cycle_count));
    push_line(&mut report, &format!("total_steps: {total_step_count}"));
    push_line(&mut report, &format!("total_cycles: {total_cycle_count}"));
    push_line(&mut report, &format!("executed_arm7tdmi_instructions: {total_executed_instruction_count}"));
    push_line(&mut report, &format!("unique_frame_fingerprints: {unique_frame_fingerprint_count}"));
    if let Some(step_error_message) = step_error_message {
        push_line(&mut report, &format!("step_error: {step_error_message}"));
    }
    if let Some(fingerprint) = final_frame_fingerprint {
        push_line(&mut report, &format!("final_frame_scanlines: {}", fingerprint.captured_scanline_count));
        push_line(&mut report, &format!("final_frame_non_black_pixels: {}", fingerprint.non_black_pixel_count));
        push_line(
            &mut report,
            &format!("final_frame_solid_raw_color: {}", format_optional_raw_color(fingerprint.solid_raw_color)),
        );
        push_line(&mut report, &format!("final_frame_hash: 0x{:016X}", fingerprint.hash));
    } else {
        push_line(&mut report, "final_frame: none");
    }
    push_line(&mut report, "");
    push_runtime_state(&mut report, runtime_state);

    if let Some(diagnostic_report) = diagnostic_report {
        push_section(&mut report, "register snapshot", diagnostic_report.register_snapshot_report());
        push_section(&mut report, "current fetch window", diagnostic_report.current_fetch_window_report());
        push_section(&mut report, "recent control transfers", diagnostic_report.recent_control_transfer_report());
        push_section(
            &mut report,
            "recent control transfer target windows",
            diagnostic_report.recent_control_transfer_target_windows_report(),
        );
        push_section(&mut report, "recent data loads", diagnostic_report.recent_data_load_report());
        push_section(&mut report, "recent data stores", diagnostic_report.recent_data_store_report());
        push_section(
            &mut report,
            "recent general register writes",
            diagnostic_report.recent_general_register_write_report(),
        );
        push_section(
            &mut report,
            "current stack producer windows",
            diagnostic_report.current_stack_window_producer_instruction_windows_report(),
        );
    } else {
        push_line(&mut report, "execution diagnostic report: unavailable");
    }

    report
}

fn push_runtime_state(
    report: &mut String,
    runtime_state: GbaMachineRuntimeState,
) {
    push_line(report, "runtime state");
    push_line(report, &format!("  execution_enabled: {}", runtime_state.execution_enabled()));
    push_line(
        report,
        &format!(
            "  current_instruction_address: {}",
            format_optional_address(runtime_state.current_instruction_address())
        ),
    );
    push_line(report, &format!("  execution_mode: {:?}", runtime_state.execution_mode()));
    push_line(report, &format!("  privilege_mode: {:?}", runtime_state.privilege_mode()));
    push_line(report, &format!("  irq_disabled: {}", runtime_state.irq_disabled()));
    push_line(report, &format!("  low_power_state: {:?}", runtime_state.low_power_state()));
    push_line(
        report,
        &format!(
            "  pending_no_bios_intr_wait_interrupt_mask: {}",
            format_optional_raw_color(runtime_state.pending_no_bios_intr_wait_interrupt_mask())
        ),
    );
    push_line(
        report,
        &format!(
            "  no_bios_irq_acknowledge_flags: 0x{:04X}",
            runtime_state.no_bios_irq_acknowledge_flags_raw_value()
        ),
    );
    push_line(report, &format!("  ime: 0x{:04X}", runtime_state.master_interrupt_enable_raw_value()));
    push_line(report, &format!("  ie: 0x{:04X}", runtime_state.interrupt_enable_raw_value()));
    push_line(report, &format!("  if: 0x{:04X}", runtime_state.interrupt_request_raw_value()));
    push_line(report, &format!("  post_boot_flag: 0x{:02X}", runtime_state.post_boot_flag()));
    push_line(report, "");
}

fn push_section(
    report: &mut String,
    title: &str,
    body: &str,
) {
    push_line(report, title);
    if body.is_empty() {
        push_line(report, "  <empty>");
    } else {
        report.push_str(body);
        if !body.ends_with('\n') {
            report.push('\n');
        }
    }
    report.push('\n');
}

fn push_line(
    report: &mut String,
    line: &str,
) {
    report.push_str(line);
    report.push('\n');
}

fn write_text_report(
    output_path: &Path,
    report: &str,
) -> Result<()> {
    let parent_directory = output_path
        .parent()
        .filter(|parent_directory| !parent_directory.as_os_str().is_empty())
        .map(Path::to_path_buf);
    if let Some(parent_directory) = parent_directory {
        fs::create_dir_all(&parent_directory).with_context(|| format!("Failed to create report directory {}", parent_directory.display()))?;
    }

    let mut output_file = fs::File::create(output_path).with_context(|| format!("Failed to create report file {}", output_path.display()))?;
    output_file
        .write_all(report.as_bytes())
        .with_context(|| format!("Failed to write report file {}", output_path.display()))?;
    println!("Wrote execution diagnostic report to {}", output_path.display());
    Ok(())
}

fn format_optional_address(address: Option<u32>) -> String {
    address
        .map(|address| format!("0x{address:08X}"))
        .unwrap_or_else(|| "-".to_string())
}

fn format_optional_raw_color(raw_color: Option<u16>) -> String {
    raw_color
        .map(|raw_color| format!("0x{raw_color:04X}"))
        .unwrap_or_else(|| "-".to_string())
}

fn parse_u64_argument(
    raw_value: &str,
    argument_name: &str,
) -> Result<u64> {
    raw_value
        .parse::<u64>()
        .with_context(|| format!("Failed to parse {argument_name} value '{raw_value}' as an unsigned integer."))
}

fn parse_u32_argument(
    raw_value: &str,
    argument_name: &str,
) -> Result<u32> {
    raw_value
        .parse::<u32>()
        .with_context(|| format!("Failed to parse {argument_name} value '{raw_value}' as an unsigned integer."))
}

fn scenario_label(scenario: ExecutionDiagnosticScenario) -> &'static str {
    match scenario {
        ExecutionDiagnosticScenario::Idle => "idle",
        ExecutionDiagnosticScenario::TapA => "tap-a",
        ExecutionDiagnosticScenario::TapAStart => "tap-a-start",
        ExecutionDiagnosticScenario::TapAStartCombo => "tap-a-start-combo",
    }
}

fn execution_diagnostic_usage_text() -> &'static str {
    "Usage: app-headless gba-exec-diagnostic --rom <path> [--scenario idle|tap-a|tap-a-start|tap-a-start-combo|advance|z-start] [--frames <count>] [--step-cycles <count>] [--out <path>]"
}

#[cfg(test)]
mod tests {
    use super::{
        DEFAULT_TAP_PRESS_MILLISECONDS, DEFAULT_TAP_RELEASE_MILLISECONDS, ExecutionDiagnosticRunReport, ExecutionDiagnosticScenario, GBA_CPU_CYCLES_PER_SECOND,
        ensure_execution_diagnostic_completed_without_step_error,
    };
    use emulation_gba_input::GbaKey;

    #[test]
    fn advance_scenario_alternates_a_and_start_taps() {
        let period_milliseconds = DEFAULT_TAP_PRESS_MILLISECONDS + DEFAULT_TAP_RELEASE_MILLISECONDS;

        assert_eq!(ExecutionDiagnosticScenario::TapAStart.pressed_keys_mask(0), GbaKey::A.bit_mask());
        assert_eq!(
            ExecutionDiagnosticScenario::TapAStart.pressed_keys_mask(milliseconds_to_cycles(DEFAULT_TAP_PRESS_MILLISECONDS)),
            0
        );
        assert_eq!(
            ExecutionDiagnosticScenario::TapAStart.pressed_keys_mask(milliseconds_to_cycles(period_milliseconds)),
            GbaKey::Start.bit_mask()
        );
        assert_eq!(
            ExecutionDiagnosticScenario::TapAStart.pressed_keys_mask(milliseconds_to_cycles(period_milliseconds * 2)),
            GbaKey::A.bit_mask()
        );
    }

    #[test]
    fn a_start_combo_scenario_taps_a_and_start_together() {
        let combo_mask = GbaKey::A.bit_mask() | GbaKey::Start.bit_mask();
        let period_milliseconds = DEFAULT_TAP_PRESS_MILLISECONDS + DEFAULT_TAP_RELEASE_MILLISECONDS;

        assert_eq!(ExecutionDiagnosticScenario::TapAStartCombo.pressed_keys_mask(0), combo_mask);
        assert_eq!(
            ExecutionDiagnosticScenario::TapAStartCombo.pressed_keys_mask(milliseconds_to_cycles(DEFAULT_TAP_PRESS_MILLISECONDS)),
            0
        );
        assert_eq!(
            ExecutionDiagnosticScenario::TapAStartCombo.pressed_keys_mask(milliseconds_to_cycles(period_milliseconds)),
            combo_mask
        );
    }

    #[test]
    fn diagnostic_command_fails_when_a_step_error_was_reported() {
        let report = ExecutionDiagnosticRunReport {
            text: "step_error: unsupported opcode".to_string(),
            step_error_message: Some("unsupported opcode".to_string()),
        };

        let command_result = ensure_execution_diagnostic_completed_without_step_error(&report);

        assert!(command_result.is_err());
    }

    fn milliseconds_to_cycles(milliseconds: u64) -> u64 {
        milliseconds * GBA_CPU_CYCLES_PER_SECOND / 1000 + GBA_CPU_CYCLES_PER_SECOND / 1000
    }
}
