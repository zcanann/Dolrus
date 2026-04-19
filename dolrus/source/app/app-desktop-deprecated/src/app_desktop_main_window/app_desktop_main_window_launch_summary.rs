use super::app_desktop_main_window_launch_execution::AppDesktopMainWindowLaunchResult;
use super::app_desktop_main_window_selection_state::plural_suffix;

const FINAL_MEDIA_LINE_PREFIX: &str = "final-media ";
const FINAL_MEDIA_KIND_FRAGMENT: &str = " kind=GameBoyAdvance ";
const FINAL_MEDIA_DISPLAY_FRAGMENT_PREFIX: &str = " display(";
const FINAL_MEDIA_RUNTIME_FRAGMENT_PREFIX: &str = " cpu(";
const FINAL_MEDIA_SERIAL_FRAGMENT_PREFIX: &str = " serial(";
const FINAL_MEDIA_HLE_FRAGMENT_PREFIX: &str = " hle=";
const FINAL_MEDIA_HARDWARE_FRAGMENT_PREFIXES: [&str; 12] = [
    " provisioned_hardware=",
    " eeprom=",
    " e_reader_scan=",
    " rumble=",
    " rtc-control=",
    " rtc-date=",
    " gpio-control=",
    " gpio-direction=",
    " gpio-data=",
    " light-sensor-luminance=",
    " gyro-sensor-sample=",
    " tilt-sensor-x-sample=",
];
const EXECUTION_DIAG_LINE_PREFIX: &str = "execution-diag ";

pub(crate) fn build_launch_result_summary_lines(last_launch_result: &AppDesktopMainWindowLaunchResult) -> Vec<String> {
    let console_launch_plans = last_launch_result.launch_plan.console_launch_plans();
    let mut summary_lines = if console_launch_plans.len() == 1 {
        vec![format!(
            "Last launch: {}.",
            console_launch_plans[0].cartridge_rom_file_path().display()
        )]
    } else {
        vec![format!(
            "Last launch: {} game{}.",
            console_launch_plans.len(),
            plural_suffix(console_launch_plans.len()),
        )]
    };

    summary_lines.extend(console_launch_plans.iter().map(|console_launch_plan| {
        format!(
            "Console {}: {}",
            console_launch_plan.console_index(),
            console_launch_plan.cartridge_rom_file_path().display(),
        )
    }));
    summary_lines.extend(last_launch_result.launch_plan.render_output_summary_lines());
    summary_lines.extend(build_headless_final_media_summary_lines(&last_launch_result.headless_output));
    summary_lines.extend(build_headless_execution_diagnostic_summary_lines(&last_launch_result.headless_output));

    if let Some(bitmap_capture) = &last_launch_result.bitmap_capture {
        summary_lines.push(format!("Bitmap capture: {} x {} pixels.", bitmap_capture.width(), bitmap_capture.height(),));
    }
    if let Some(bitmap_viewer_open_error_message) = &last_launch_result.bitmap_viewer_open_error_message {
        summary_lines.push(format!("Bitmap viewer open failed: {bitmap_viewer_open_error_message}"));
    }

    if let Some(opened_html_viewer_file_path) = &last_launch_result.opened_html_viewer_file_path {
        summary_lines.push(format!("Browser open: {}", opened_html_viewer_file_path.display(),));
    } else if let Some(html_viewer_open_error_message) = &last_launch_result.html_viewer_open_error_message {
        summary_lines.push(format!("Browser open failed: {html_viewer_open_error_message}",));
    } else if last_launch_result.launch_plan.publishes_html_viewer() {
        summary_lines.push("Browser open: use the Launch Output action to reopen the published viewer.".to_owned());
    }

    summary_lines
}

fn build_headless_final_media_summary_lines(headless_output: &str) -> Vec<String> {
    let mut summary_lines = Vec::new();

    for line in headless_output.lines() {
        summary_lines.extend(parse_headless_final_media_summary_lines(line));
    }

    summary_lines
}

fn build_headless_execution_diagnostic_summary_lines(headless_output: &str) -> Vec<String> {
    let mut console_summaries = Vec::new();

    for line in headless_output.lines() {
        let Some((console_index, payload)) = parse_headless_execution_diagnostic_payload(line) else {
            continue;
        };
        let payload = payload.trim_start();

        let Some(console_summary) = console_summary_for_console_index(&mut console_summaries, console_index) else {
            continue;
        };
        if console_summary.primary_payload.is_none() {
            console_summary.primary_payload = Some(payload.to_owned());
            continue;
        }
        if console_summary.secondary_payload.is_none() && !payload.ends_with(':') {
            console_summary.secondary_payload = Some(payload.to_owned());
        }
    }

    let mut summary_lines = Vec::new();
    for console_summary in console_summaries {
        if let Some(primary_payload) = console_summary.primary_payload {
            summary_lines.push(format!("Execution diag console {}: {primary_payload}", console_summary.console_index));
        }
        if let Some(secondary_payload) = console_summary.secondary_payload {
            summary_lines.push(format!("Execution diag console {}: {secondary_payload}", console_summary.console_index));
        }
    }

    summary_lines
}

fn parse_headless_final_media_summary_lines(line: &str) -> Vec<String> {
    if !line.starts_with(FINAL_MEDIA_LINE_PREFIX) {
        return Vec::new();
    }

    let Some(console_index) = line
        .split_whitespace()
        .find_map(|field| field.strip_prefix("console="))
    else {
        return Vec::new();
    };
    let payload = line
        .split_once(FINAL_MEDIA_KIND_FRAGMENT)
        .map(|(_, payload)| payload)
        .unwrap_or(line);

    let mut fragment_start_indices = Vec::new();
    push_fragment_start_index(&mut fragment_start_indices, payload, FINAL_MEDIA_DISPLAY_FRAGMENT_PREFIX, "Display");
    push_fragment_start_index(&mut fragment_start_indices, payload, FINAL_MEDIA_RUNTIME_FRAGMENT_PREFIX, "CPU / IRQ");
    push_fragment_start_index(&mut fragment_start_indices, payload, FINAL_MEDIA_SERIAL_FRAGMENT_PREFIX, "Serial");
    push_fragment_start_index(&mut fragment_start_indices, payload, FINAL_MEDIA_HLE_FRAGMENT_PREFIX, "Recent HLE");
    if let Some(hardware_fragment_start_index) = find_first_fragment_start_index(payload, &FINAL_MEDIA_HARDWARE_FRAGMENT_PREFIXES) {
        fragment_start_indices.push((hardware_fragment_start_index, "Cartridge hardware"));
    }
    fragment_start_indices.sort_by_key(|(fragment_start_index, _)| *fragment_start_index);

    let mut summary_lines = Vec::new();
    let media_summary_end = fragment_start_indices
        .first()
        .map(|(fragment_start_index, _)| *fragment_start_index)
        .unwrap_or(payload.len());
    let media_summary = payload[..media_summary_end].trim();
    if !media_summary.is_empty() {
        summary_lines.push(format!("Final media console {console_index}: {media_summary}"));
    }

    for (fragment_index, (fragment_start_index, fragment_label)) in fragment_start_indices.iter().enumerate() {
        let next_fragment_start_index = fragment_start_indices
            .get(fragment_index + 1)
            .map(|(next_fragment_start_index, _)| *next_fragment_start_index)
            .unwrap_or(payload.len());
        let fragment_payload = payload[*fragment_start_index..next_fragment_start_index].trim();
        if fragment_payload.is_empty() {
            continue;
        }

        summary_lines.push(format!("{fragment_label} console {console_index}: {fragment_payload}"));
    }

    summary_lines
}

fn push_fragment_start_index(
    fragment_start_indices: &mut Vec<(usize, &'static str)>,
    payload: &str,
    fragment_prefix: &str,
    fragment_label: &'static str,
) {
    if let Some(fragment_start_index) = payload.find(fragment_prefix) {
        fragment_start_indices.push((fragment_start_index, fragment_label));
    }
}

fn find_first_fragment_start_index(
    payload: &str,
    fragment_prefixes: &[&str],
) -> Option<usize> {
    fragment_prefixes
        .iter()
        .filter_map(|fragment_prefix| payload.find(fragment_prefix))
        .min()
}

fn parse_headless_execution_diagnostic_payload(line: &str) -> Option<(&str, &str)> {
    let remaining_line = line.strip_prefix(EXECUTION_DIAG_LINE_PREFIX)?;
    let remaining_line = remaining_line.split_once(' ')?.1;
    let (console_field, payload) = remaining_line.split_once(' ')?;
    let console_index = console_field.strip_prefix("console=")?;

    Some((console_index, payload))
}

fn console_summary_for_console_index<'a>(
    console_summaries: &'a mut Vec<HeadlessExecutionDiagnosticConsoleSummary>,
    console_index: &'a str,
) -> Option<&'a mut HeadlessExecutionDiagnosticConsoleSummary> {
    if let Some(summary_index) = console_summaries
        .iter()
        .position(|console_summary| console_summary.console_index == console_index)
    {
        return console_summaries.get_mut(summary_index);
    }

    console_summaries.push(HeadlessExecutionDiagnosticConsoleSummary::new(console_index.to_owned()));
    console_summaries.last_mut()
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct HeadlessExecutionDiagnosticConsoleSummary {
    console_index: String,
    primary_payload: Option<String>,
    secondary_payload: Option<String>,
}

impl HeadlessExecutionDiagnosticConsoleSummary {
    fn new(console_index: String) -> Self {
        Self {
            console_index,
            primary_payload: None,
            secondary_payload: None,
        }
    }
}
