use super::app_desktop_main_window_launch_execution::AppDesktopMainWindowLaunchResult;
use super::app_desktop_main_window_selection_state::plural_suffix;

const FINAL_MEDIA_LINE_PREFIX: &str = "final-media ";
const FINAL_MEDIA_KIND_FRAGMENT: &str = " kind=GameBoyAdvance ";
const EXECUTION_DIAG_LINE_PREFIX: &str = "execution-diag ";

pub(crate) fn build_launch_result_summary_lines(last_launch_result: &AppDesktopMainWindowLaunchResult) -> Vec<String> {
    let console_launch_plans = last_launch_result.launch_plan.console_launch_plans();
    let mut summary_lines = vec![format!(
        "Last launch: {} game{}.",
        console_launch_plans.len(),
        plural_suffix(console_launch_plans.len()),
    )];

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
    headless_output
        .lines()
        .filter_map(parse_headless_final_media_summary_line)
        .collect()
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

fn parse_headless_final_media_summary_line(line: &str) -> Option<String> {
    if !line.starts_with(FINAL_MEDIA_LINE_PREFIX) {
        return None;
    }

    let console_index = line
        .split_whitespace()
        .find_map(|field| field.strip_prefix("console="))?;
    let payload = line
        .split_once(FINAL_MEDIA_KIND_FRAGMENT)
        .map(|(_, payload)| payload)
        .unwrap_or(line);

    Some(format!("Final media console {console_index}: {payload}"))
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
