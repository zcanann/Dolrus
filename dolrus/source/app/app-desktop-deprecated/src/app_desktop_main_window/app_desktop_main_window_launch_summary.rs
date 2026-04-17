use super::app_desktop_main_window_launch_execution::AppDesktopMainWindowLaunchResult;
use super::app_desktop_main_window_selection_state::plural_suffix;
use crate::AppDesktopGbaRenderOutputKind;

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
    summary_lines.push(format!(
        "Render output ({}): {}",
        last_launch_result.launch_plan.render_output_kind().label(),
        last_launch_result
            .launch_plan
            .render_output_file_path()
            .display(),
    ));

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
    } else if last_launch_result.launch_plan.render_output_kind() == AppDesktopGbaRenderOutputKind::HtmlViewer {
        summary_lines.push("Browser open: use the Launch Output action to reopen the published viewer.".to_owned());
    }

    summary_lines
}
