use crate::boot_smoke_frame_analysis::{BootSmokeFrameFingerprint, fingerprint_visible_frame};
use anyhow::{Context, Result, bail};
use emulation_gba_input::GbaKey;
use runtime_gba_session::RuntimeGbaLinkedSession;
use serde::Serialize;
use std::{
    collections::HashSet,
    ffi::OsStr,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

const DEFAULT_DURATION_SECONDS: u64 = 20;
const DEFAULT_POLL_MILLISECONDS: u64 = 16;
const DEFAULT_TAP_PRESS_MILLISECONDS: u64 = 120;
const DEFAULT_TAP_RELEASE_MILLISECONDS: u64 = 240;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BootSmokeScenario {
    Idle,
    TapA,
}

impl BootSmokeScenario {
    fn from_str(value: &str) -> Result<Self> {
        match value {
            "idle" => Ok(Self::Idle),
            "tap-a" => Ok(Self::TapA),
            _ => bail!("Unsupported boot smoke scenario: {value}"),
        }
    }

    fn pressed_keys_mask(
        self,
        elapsed: Duration,
        options: &BootSmokeOptions,
    ) -> u16 {
        match self {
            Self::Idle => 0,
            Self::TapA => {
                let period_millis = options
                    .tap_press_milliseconds
                    .saturating_add(options.tap_release_milliseconds);
                if period_millis == 0 {
                    return 0;
                }

                let elapsed_period_millis = (elapsed.as_millis() as u64) % period_millis;
                if elapsed_period_millis < options.tap_press_milliseconds {
                    GbaKey::A.bit_mask()
                } else {
                    0
                }
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct BootSmokeOptions {
    duration: Duration,
    json_output_path: Option<PathBuf>,
    poll_interval: Duration,
    rom_directory: Option<PathBuf>,
    rom_paths: Vec<PathBuf>,
    scenarios: Vec<BootSmokeScenario>,
    tap_press_milliseconds: u64,
    tap_release_milliseconds: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BootSmokeStatus {
    WorkerError,
    NoFrameObserved,
    OnlyBlankFramesObserved,
    StaticVisibleFrame,
    VisibleProgress,
}

impl BootSmokeStatus {
    pub const fn is_success(self) -> bool {
        matches!(self, Self::StaticVisibleFrame | Self::VisibleProgress)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct BootSmokeCaseReport {
    duration_milliseconds: u64,
    final_status: BootSmokeStatus,
    first_frame_milliseconds: Option<u64>,
    first_non_blank_frame_milliseconds: Option<u64>,
    frame_serial_updates_observed: u64,
    max_captured_scanline_count: u16,
    max_non_black_pixel_count: u32,
    rom_path: String,
    scenario: BootSmokeScenario,
    unique_frame_fingerprint_count: usize,
    unique_non_blank_frame_fingerprint_count: usize,
    worker_error_message: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct BootSmokeBatchReport {
    case_reports: Vec<BootSmokeCaseReport>,
}

pub fn run_boot_smoke_command(arguments: impl IntoIterator<Item = String>) -> Result<()> {
    let options = parse_boot_smoke_options(arguments)?;
    let mut rom_paths = options.rom_paths.clone();

    if let Some(rom_directory) = &options.rom_directory {
        rom_paths.extend(discover_gba_roms(rom_directory)?);
    }

    if rom_paths.is_empty() {
        bail!("No ROM paths were provided. Use --rom <path> or --rom-dir <directory>.");
    }

    rom_paths.sort();
    rom_paths.dedup();

    let mut case_reports = Vec::new();
    for rom_path in &rom_paths {
        for &scenario in &options.scenarios {
            let case_report = run_boot_smoke_case(rom_path, scenario, &options)?;
            print_case_report(&case_report);
            case_reports.push(case_report);
        }
    }

    let batch_report = BootSmokeBatchReport { case_reports };
    if let Some(json_output_path) = &options.json_output_path {
        write_json_report(json_output_path, &batch_report)?;
    }

    if batch_report
        .case_reports
        .iter()
        .all(|case_report| case_report.final_status.is_success())
    {
        return Ok(());
    }

    bail!("One or more boot smoke cases did not reach a visible bootable state.");
}

pub fn usage_text() -> &'static str {
    "Usage: app-headless gba-boot-smoke [--rom <path>]... [--rom-dir <directory>] [--scenario idle|tap-a]... [--duration-seconds <seconds>] [--poll-ms <milliseconds>] [--tap-press-ms <milliseconds>] [--tap-release-ms <milliseconds>] [--json-out <path>]"
}

fn parse_boot_smoke_options(arguments: impl IntoIterator<Item = String>) -> Result<BootSmokeOptions> {
    let mut duration = Duration::from_secs(DEFAULT_DURATION_SECONDS);
    let mut json_output_path = None;
    let mut poll_interval = Duration::from_millis(DEFAULT_POLL_MILLISECONDS);
    let mut rom_directory = None;
    let mut rom_paths = Vec::new();
    let mut scenarios = Vec::new();
    let mut tap_press_milliseconds = DEFAULT_TAP_PRESS_MILLISECONDS;
    let mut tap_release_milliseconds = DEFAULT_TAP_RELEASE_MILLISECONDS;

    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--rom" => {
                let rom_path = arguments.next().context("Missing ROM path after --rom.")?;
                rom_paths.push(PathBuf::from(rom_path));
            }
            "--rom-dir" => {
                let directory = arguments
                    .next()
                    .context("Missing directory path after --rom-dir.")?;
                rom_directory = Some(PathBuf::from(directory));
            }
            "--scenario" => {
                let scenario = arguments
                    .next()
                    .context("Missing scenario name after --scenario.")?;
                scenarios.push(BootSmokeScenario::from_str(&scenario)?);
            }
            "--duration-seconds" => {
                let seconds = arguments
                    .next()
                    .context("Missing value after --duration-seconds.")?;
                duration = Duration::from_secs(parse_u64_argument(&seconds, "--duration-seconds")?);
            }
            "--poll-ms" => {
                let milliseconds = arguments.next().context("Missing value after --poll-ms.")?;
                poll_interval = Duration::from_millis(parse_u64_argument(&milliseconds, "--poll-ms")?);
            }
            "--tap-press-ms" => {
                let milliseconds = arguments
                    .next()
                    .context("Missing value after --tap-press-ms.")?;
                tap_press_milliseconds = parse_u64_argument(&milliseconds, "--tap-press-ms")?;
            }
            "--tap-release-ms" => {
                let milliseconds = arguments
                    .next()
                    .context("Missing value after --tap-release-ms.")?;
                tap_release_milliseconds = parse_u64_argument(&milliseconds, "--tap-release-ms")?;
            }
            "--json-out" => {
                let path = arguments.next().context("Missing path after --json-out.")?;
                json_output_path = Some(PathBuf::from(path));
            }
            "--help" | "-h" => {
                println!("{}", usage_text());
                std::process::exit(0);
            }
            other => bail!("Unsupported argument: {other}\n{}", usage_text()),
        }
    }

    if scenarios.is_empty() {
        scenarios.push(BootSmokeScenario::Idle);
        scenarios.push(BootSmokeScenario::TapA);
    }

    Ok(BootSmokeOptions {
        duration,
        json_output_path,
        poll_interval,
        rom_directory,
        rom_paths,
        scenarios,
        tap_press_milliseconds,
        tap_release_milliseconds,
    })
}

fn run_boot_smoke_case(
    rom_path: &Path,
    scenario: BootSmokeScenario,
    options: &BootSmokeOptions,
) -> Result<BootSmokeCaseReport> {
    let session = RuntimeGbaLinkedSession::load_repeated_rom_path(rom_path, 1, Arc::new(|| {}))
        .with_context(|| format!("Failed to start headless GBA session for {}", rom_path.display()))?;
    let start_instant = Instant::now();
    let mut first_frame_milliseconds = None;
    let mut first_non_blank_frame_milliseconds = None;
    let mut frame_serial_updates_observed = 0u64;
    let mut last_observed_frame_serial = None;
    let mut max_captured_scanline_count = 0u16;
    let mut max_non_black_pixel_count = 0u32;
    let mut unique_frame_fingerprints = HashSet::<BootSmokeFrameFingerprint>::new();
    let mut unique_non_blank_frame_fingerprints = HashSet::<BootSmokeFrameFingerprint>::new();
    let mut worker_error_message = None;

    while start_instant.elapsed() < options.duration {
        let elapsed = start_instant.elapsed();
        session.set_pressed_keys_mask_for_all(scenario.pressed_keys_mask(elapsed, options));

        if let Some(next_worker_error_message) = session.take_error_message() {
            worker_error_message = Some(next_worker_error_message);
            break;
        }

        if let Some(frame_stats) = session
            .with_frame_state(|frame_serial, published_frames| {
                let first_frame = published_frames.first()?;
                Some((frame_serial, fingerprint_visible_frame(first_frame.visible_frame())))
            })
            .flatten()
        {
            let (frame_serial, fingerprint) = frame_stats;
            if last_observed_frame_serial != Some(frame_serial) {
                frame_serial_updates_observed = frame_serial_updates_observed.saturating_add(1);
                last_observed_frame_serial = Some(frame_serial);
            }

            if first_frame_milliseconds.is_none() {
                first_frame_milliseconds = Some(elapsed.as_millis() as u64);
            }

            max_captured_scanline_count = max_captured_scanline_count.max(fingerprint.captured_scanline_count);
            max_non_black_pixel_count = max_non_black_pixel_count.max(fingerprint.non_black_pixel_count);
            unique_frame_fingerprints.insert(fingerprint);
            if fingerprint.non_black_pixel_count != 0 {
                unique_non_blank_frame_fingerprints.insert(fingerprint);
                if first_non_blank_frame_milliseconds.is_none() {
                    first_non_blank_frame_milliseconds = Some(elapsed.as_millis() as u64);
                }
            }
        }

        thread::sleep(options.poll_interval);
    }

    session.set_pressed_keys_mask_for_all(0);
    if worker_error_message.is_none() {
        worker_error_message = session.take_error_message();
    }

    let final_status = if worker_error_message.is_some() {
        BootSmokeStatus::WorkerError
    } else if unique_frame_fingerprints.is_empty() {
        BootSmokeStatus::NoFrameObserved
    } else if unique_non_blank_frame_fingerprints.is_empty() {
        BootSmokeStatus::OnlyBlankFramesObserved
    } else if unique_non_blank_frame_fingerprints.len() == 1 {
        BootSmokeStatus::StaticVisibleFrame
    } else {
        BootSmokeStatus::VisibleProgress
    };

    Ok(BootSmokeCaseReport {
        duration_milliseconds: options.duration.as_millis() as u64,
        final_status,
        first_frame_milliseconds,
        first_non_blank_frame_milliseconds,
        frame_serial_updates_observed,
        max_captured_scanline_count,
        max_non_black_pixel_count,
        rom_path: rom_path.display().to_string(),
        scenario,
        unique_frame_fingerprint_count: unique_frame_fingerprints.len(),
        unique_non_blank_frame_fingerprint_count: unique_non_blank_frame_fingerprints.len(),
        worker_error_message,
    })
}

fn discover_gba_roms(rom_directory: &Path) -> Result<Vec<PathBuf>> {
    let mut discovered_rom_paths = Vec::new();
    let mut pending_directories = vec![rom_directory.to_path_buf()];

    while let Some(directory_path) = pending_directories.pop() {
        let directory_entries = fs::read_dir(&directory_path).with_context(|| format!("Failed to read ROM directory {}", directory_path.display()))?;
        for directory_entry in directory_entries {
            let directory_entry = directory_entry.with_context(|| format!("Failed to read an entry under {}", directory_path.display()))?;
            let entry_path = directory_entry.path();
            let file_type = directory_entry
                .file_type()
                .with_context(|| format!("Failed to read file type for {}", entry_path.display()))?;
            if file_type.is_dir() {
                pending_directories.push(entry_path);
                continue;
            }

            if file_type.is_file() && entry_path.extension() == Some(OsStr::new("gba")) {
                discovered_rom_paths.push(entry_path);
            }
        }
    }

    Ok(discovered_rom_paths)
}

fn write_json_report(
    output_path: &Path,
    batch_report: &BootSmokeBatchReport,
) -> Result<()> {
    let serialized_report = serde_json::to_string_pretty(batch_report).context("Failed to serialize boot smoke report to JSON.")?;
    let parent_directory = output_path
        .parent()
        .filter(|parent_directory| !parent_directory.as_os_str().is_empty())
        .map(Path::to_path_buf);
    if let Some(parent_directory) = parent_directory {
        fs::create_dir_all(&parent_directory).with_context(|| format!("Failed to create JSON report directory {}", parent_directory.display()))?;
    }

    let mut output_file = fs::File::create(output_path).with_context(|| format!("Failed to create JSON report file {}", output_path.display()))?;
    output_file
        .write_all(serialized_report.as_bytes())
        .with_context(|| format!("Failed to write JSON report file {}", output_path.display()))?;
    println!("Wrote boot smoke report to {}", output_path.display());
    Ok(())
}

fn print_case_report(case_report: &BootSmokeCaseReport) {
    println!(
        "[{:?}] {} [{}] frames={} unique={} nonblank_unique={} first_frame_ms={} first_nonblank_ms={} max_scanlines={} max_nonblack_pixels={}",
        case_report.final_status,
        case_report.rom_path,
        scenario_label(case_report.scenario),
        case_report.frame_serial_updates_observed,
        case_report.unique_frame_fingerprint_count,
        case_report.unique_non_blank_frame_fingerprint_count,
        case_report
            .first_frame_milliseconds
            .map(|milliseconds| milliseconds.to_string())
            .unwrap_or_else(|| "-".to_string()),
        case_report
            .first_non_blank_frame_milliseconds
            .map(|milliseconds| milliseconds.to_string())
            .unwrap_or_else(|| "-".to_string()),
        case_report.max_captured_scanline_count,
        case_report.max_non_black_pixel_count,
    );

    if let Some(worker_error_message) = &case_report.worker_error_message {
        println!("  worker error: {worker_error_message}");
    }
}

fn parse_u64_argument(
    raw_value: &str,
    argument_name: &str,
) -> Result<u64> {
    raw_value
        .parse::<u64>()
        .with_context(|| format!("Failed to parse {argument_name} value '{raw_value}' as an unsigned integer."))
}

fn scenario_label(scenario: BootSmokeScenario) -> &'static str {
    match scenario {
        BootSmokeScenario::Idle => "idle",
        BootSmokeScenario::TapA => "tap-a",
    }
}

#[cfg(test)]
mod tests {
    use super::{BootSmokeScenario, parse_boot_smoke_options};

    #[test]
    fn parse_boot_smoke_options_defaults_to_idle_and_tap_a() {
        let options = parse_boot_smoke_options(["--rom".to_string(), "test.gba".to_string()]).unwrap();

        assert_eq!(options.scenarios, vec![BootSmokeScenario::Idle, BootSmokeScenario::TapA]);
        assert_eq!(options.rom_paths.len(), 1);
    }

    #[test]
    fn parse_boot_smoke_options_accepts_explicit_scenarios() {
        let options = parse_boot_smoke_options([
            "--rom".to_string(),
            "test.gba".to_string(),
            "--scenario".to_string(),
            "idle".to_string(),
        ])
        .unwrap();

        assert_eq!(options.scenarios, vec![BootSmokeScenario::Idle]);
    }
}
