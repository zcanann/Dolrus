use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use common_errors::DolrusError;

use crate::headless_gba_keypad_text::format_pressed_keys_labels;
use crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackReport;
use crate::headless_gba_linked_session_frame_grid::{GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT, GBA_VISIBLE_SCANLINE_COUNT, build_frame_grid_console_views};
use crate::headless_gba_linked_session_run_outcome::HeadlessGbaLinkedSessionRunTermination;
use crate::headless_gba_linked_session_runner::HeadlessGbaLinkedSessionRunOutcome;

pub(crate) fn write_gba_linked_session_html_viewer(
    output_file_path: &Path,
    run_outcome: &HeadlessGbaLinkedSessionRunOutcome,
    writeback_reports: &[HeadlessGbaLinkedSessionCartridgeSaveWritebackReport],
) -> Result<(), DolrusError> {
    if let Some(parent_directory) = output_file_path.parent() {
        if !parent_directory.as_os_str().is_empty() {
            fs::create_dir_all(parent_directory).map_err(|error| {
                DolrusError::new(format!(
                    "app-headless could not create the HTML viewer output directory '{}': {error}",
                    parent_directory.display()
                ))
            })?;
        }
    }

    let html_document = build_gba_linked_session_html_viewer_document(run_outcome, writeback_reports);
    fs::write(output_file_path, html_document).map_err(|error| {
        DolrusError::new(format!(
            "app-headless could not write the HTML viewer output file '{}': {error}",
            output_file_path.display()
        ))
    })
}

fn build_gba_linked_session_html_viewer_document(
    run_outcome: &HeadlessGbaLinkedSessionRunOutcome,
    writeback_reports: &[HeadlessGbaLinkedSessionCartridgeSaveWritebackReport],
) -> String {
    let console_cards = build_frame_grid_console_views(run_outcome, writeback_reports);
    let run_summary = run_outcome.summary_view();
    let completion_target_reached = run_summary.termination() != HeadlessGbaLinkedSessionRunTermination::MaxSessionStepCountReached;
    let session_activity_entries = build_html_viewer_session_activity_entries(run_outcome);
    let mut html_document = String::new();

    html_document.push_str(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>Dolrus GBA Session Viewer</title>\n<style>\n:root {\n  color-scheme: light;\n  --page-background: #f4efe2;\n  --panel-background: rgba(255, 250, 241, 0.95);\n  --panel-border: #d7c8ad;\n  --panel-shadow: rgba(58, 41, 20, 0.14);\n  --ink-strong: #23180d;\n  --ink-soft: #6f5d49;\n  --accent: #a24b2a;\n  --accent-soft: #f0d4b6;\n}\n* {\n  box-sizing: border-box;\n}\nbody {\n  margin: 0;\n  min-height: 100vh;\n  font-family: Georgia, \"Palatino Linotype\", serif;\n  color: var(--ink-strong);\n  background:\n    radial-gradient(circle at top left, rgba(223, 182, 138, 0.55), transparent 32%),\n    radial-gradient(circle at top right, rgba(156, 83, 45, 0.2), transparent 26%),\n    linear-gradient(180deg, #fbf5e8 0%, var(--page-background) 100%);\n}\nmain {\n  width: min(1500px, calc(100vw - 32px));\n  margin: 0 auto;\n  padding: 32px 0 48px;\n}\nheader {\n  margin-bottom: 24px;\n}\nh1 {\n  margin: 0;\n  font-size: clamp(2rem, 3vw, 3.4rem);\n  line-height: 1;\n}\nheader p {\n  margin: 10px 0 0;\n  max-width: 72ch;\n  color: var(--ink-soft);\n  font-size: 1rem;\n}\n.section-heading {\n  margin: 28px 0 10px;\n  font-size: 1.3rem;\n}\n.section-copy {\n  margin: 0 0 14px;\n  color: var(--ink-soft);\n  font-size: 0.95rem;\n}\n.viewer-summary {\n  display: grid;\n  grid-template-columns: repeat(auto-fit, minmax(170px, 1fr));\n  gap: 12px;\n  margin: 24px 0;\n}\n.summary-card,\n.console-card,\n.activity-entry {\n  background: var(--panel-background);\n  border: 1px solid var(--panel-border);\n  border-radius: 18px;\n  box-shadow: 0 18px 42px -28px var(--panel-shadow);\n}\n.summary-card {\n  padding: 16px 18px;\n}\n.summary-card strong {\n  display: block;\n  font-size: 1.5rem;\n}\n.summary-card span {\n  color: var(--ink-soft);\n  font-size: 0.95rem;\n}\n.console-grid {\n  display: grid;\n  grid-template-columns: repeat(auto-fit, minmax(320px, 1fr));\n  gap: 18px;\n}\n.console-card {\n  padding: 16px;\n}\n.console-card__header {\n  display: flex;\n  align-items: start;\n  justify-content: space-between;\n  gap: 12px;\n  margin-bottom: 12px;\n}\n.console-card__title {\n  margin: 0;\n  font-size: 1.2rem;\n}\n.console-card__badge {\n  white-space: nowrap;\n  padding: 6px 10px;\n  border-radius: 999px;\n  background: var(--accent-soft);\n  color: var(--accent);\n  font-size: 0.82rem;\n  font-weight: 700;\n  letter-spacing: 0.04em;\n  text-transform: uppercase;\n}\n.console-card__frame {\n  width: 100%;\n  aspect-ratio: 3 / 2;\n  border-radius: 12px;\n  border: 1px solid rgba(35, 24, 13, 0.12);\n  background: linear-gradient(180deg, #1f1a16, #090807);\n  image-rendering: pixelated;\n  image-rendering: crisp-edges;\n}\n.console-card__meta,\n.activity-entry__counts {\n  display: grid;\n  grid-template-columns: repeat(auto-fit, minmax(140px, 1fr));\n  gap: 10px;\n  margin-top: 14px;\n}\n.console-card__meta-block,\n.activity-entry__count {\n  padding: 10px 12px;\n  border-radius: 12px;\n  background: rgba(255, 246, 232, 0.85);\n  border: 1px solid rgba(162, 75, 42, 0.12);\n}\n.console-card__meta-label,\n.activity-entry__count-label {\n  display: block;\n  margin-bottom: 4px;\n  color: var(--ink-soft);\n  font-size: 0.78rem;\n  text-transform: uppercase;\n  letter-spacing: 0.06em;\n}\n.console-card__meta-value,\n.activity-entry__count-value {\n  font-size: 0.95rem;\n  word-break: break-word;\n}\n.console-card__status,\n.activity-entry__status {\n  margin: 12px 0 0;\n  color: var(--ink-soft);\n  font-size: 0.92rem;\n}\n.activity-list {\n  display: grid;\n  gap: 14px;\n}\n.activity-entry {\n  padding: 16px;\n}\n.activity-entry__header {\n  display: flex;\n  align-items: baseline;\n  justify-content: space-between;\n  gap: 12px;\n}\n.activity-entry__title {\n  margin: 0;\n  font-size: 1.08rem;\n}\n.activity-entry__tag {\n  white-space: nowrap;\n  padding: 4px 10px;\n  border-radius: 999px;\n  background: rgba(162, 75, 42, 0.1);\n  color: var(--accent);\n  font-size: 0.8rem;\n  font-weight: 700;\n  letter-spacing: 0.04em;\n  text-transform: uppercase;\n}\n@media (max-width: 640px) {\n  main {\n    width: min(100vw - 20px, 1500px);\n    padding-top: 20px;\n  }\n\n  .console-grid {\n    grid-template-columns: 1fr;\n  }\n\n  .activity-entry__header {\n    flex-direction: column;\n    align-items: start;\n  }\n}\n</style>\n</head>\n<body>\n<main>\n<header>\n<h1>Dolrus GBA Session Viewer</h1>\n<p>Rendered from actual frame publications captured by the owner-facing linked-session app path. The layout automatically expands to any configured console count so one viewer can inspect a whole lab.</p>\n</header>\n",
    );

    let first_frame_index = run_outcome
        .first_frame_index()
        .map_or_else(|| "none".to_owned(), |frame_index| frame_index.to_string());
    let last_frame_index = run_outcome
        .last_frame_index()
        .map_or_else(|| "none".to_owned(), |frame_index| frame_index.to_string());

    let _ = write!(
        html_document,
        "<section class=\"viewer-summary\"><article class=\"summary-card\"><strong>{}</strong><span>Session id</span></article><article class=\"summary-card\"><strong>{}</strong><span>Attached consoles</span></article><article class=\"summary-card\"><strong>{}</strong><span>Published frames</span></article><article class=\"summary-card\"><strong>{}</strong><span>Session steps</span></article><article class=\"summary-card\"><strong>{}</strong><span>Blocked JoyBus waits</span></article><article class=\"summary-card\"><strong>{}</strong><span>Serviced JoyBus commands</span></article><article class=\"summary-card\"><strong>{}</strong><span>Save write-backs</span></article><article class=\"summary-card\"><strong>{}</strong><span>Completion target reached</span></article><article class=\"summary-card\"><strong>{}</strong><span>Termination</span></article><article class=\"summary-card\"><strong>{}</strong><span>First frame</span></article><article class=\"summary-card\"><strong>{}</strong><span>Last frame</span></article></section>\n",
        run_outcome.session_id().0,
        run_summary.attached_console_count(),
        run_summary.completed_frame_publication_count(),
        run_summary.session_step_count(),
        run_summary.blocked_joybus_wait_count(),
        run_summary.serviced_joybus_command_count(),
        writeback_reports.len(),
        if completion_target_reached { "yes" } else { "no" },
        escape_html_text(format_html_viewer_termination_label(run_summary.termination())),
        escape_html_text(&first_frame_index),
        escape_html_text(&last_frame_index),
    );

    let _ = write!(
        html_document,
        "<section class=\"console-grid\" data-console-count=\"{}\">\n",
        console_cards.len()
    );

    for console_card in &console_cards {
        let frame_badge = console_card
            .frame_index
            .map_or_else(|| "No Frame".to_owned(), |frame_index| format!("Frame {frame_index}"));
        let publication_status = if console_card.frame_index.is_some() {
            format!(
                "Published scanlines: {} of {} visible lines.",
                console_card.captured_scanline_count, GBA_VISIBLE_SCANLINE_COUNT
            )
        } else {
            "No completed frame published yet for this console.".to_owned()
        };

        let _ = write!(
            html_document,
            "<article class=\"console-card\"><div class=\"console-card__header\"><div><h2 class=\"console-card__title\">Console {}</h2><div class=\"console-card__status\">{}</div></div><div class=\"console-card__badge\">{}</div></div><canvas class=\"console-card__frame\" id=\"console-canvas-{}\" width=\"{}\" height=\"{}\"></canvas><div class=\"console-card__meta\"><div class=\"console-card__meta-block\"><span class=\"console-card__meta-label\">Boot</span><span class=\"console-card__meta-value\">{}</span></div><div class=\"console-card__meta-block\"><span class=\"console-card__meta-label\">Media</span><span class=\"console-card__meta-value\">{}</span></div><div class=\"console-card__meta-block\"><span class=\"console-card__meta-label\">Provenance</span><span class=\"console-card__meta-value\">{}</span></div><div class=\"console-card__meta-block\"><span class=\"console-card__meta-label\">ROM Path</span><span class=\"console-card__meta-value\">{}</span></div><div class=\"console-card__meta-block\"><span class=\"console-card__meta-label\">Display</span><span class=\"console-card__meta-value\">{}</span></div><div class=\"console-card__meta-block\"><span class=\"console-card__meta-label\">Display Status</span><span class=\"console-card__meta-value\">{}</span></div><div class=\"console-card__meta-block\"><span class=\"console-card__meta-label\">CPU / IRQ</span><span class=\"console-card__meta-value\">{}</span></div><div class=\"console-card__meta-block\"><span class=\"console-card__meta-label\">Recent HLE</span><span class=\"console-card__meta-value\">{}</span></div><div class=\"console-card__meta-block\"><span class=\"console-card__meta-label\">Pressed Keys</span><span class=\"console-card__meta-value\">{}</span></div><div class=\"console-card__meta-block\"><span class=\"console-card__meta-label\">Last Input Step</span><span class=\"console-card__meta-value\">{}</span></div><div class=\"console-card__meta-block\"><span class=\"console-card__meta-label\">JoyBus</span><span class=\"console-card__meta-value\">{}</span></div><div class=\"console-card__meta-block\"><span class=\"console-card__meta-label\">Last JoyBus Step</span><span class=\"console-card__meta-value\">{}</span></div><div class=\"console-card__meta-block\"><span class=\"console-card__meta-label\">Cartridge HW</span><span class=\"console-card__meta-value\">{}</span></div><div class=\"console-card__meta-block\"><span class=\"console-card__meta-label\">Save Writeback</span><span class=\"console-card__meta-value\">{}</span></div><div class=\"console-card__meta-block\"><span class=\"console-card__meta-label\">Last Save Step</span><span class=\"console-card__meta-value\">{}</span></div><div class=\"console-card__meta-block\"><span class=\"console-card__meta-label\">Captured Scanlines</span><span class=\"console-card__meta-value\">{}</span></div></div></article>\n",
            console_card.console_index,
            escape_html_text(&publication_status),
            escape_html_text(&frame_badge),
            console_card.console_index,
            GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT,
            GBA_VISIBLE_SCANLINE_COUNT,
            escape_html_text(&console_card.boot_label),
            escape_html_text(&console_card.media_label),
            escape_html_text(&console_card.provenance_label),
            escape_html_text(&console_card.rom_path_label),
            escape_html_text(&console_card.display_label),
            escape_html_text(&console_card.display_status_label),
            escape_html_text(&console_card.runtime_label),
            escape_html_text(&console_card.recent_hle_label),
            escape_html_text(&console_card.pressed_keys_label),
            escape_html_text(&console_card.last_input_step_label),
            escape_html_text(&console_card.joybus_label),
            escape_html_text(&console_card.last_joybus_step_label),
            escape_html_text(&console_card.cartridge_hardware_label),
            escape_html_text(&console_card.save_writeback_label),
            escape_html_text(&console_card.last_save_writeback_step_label),
            console_card.captured_scanline_count,
        );
    }

    if !session_activity_entries.is_empty() {
        html_document.push_str(
            "</section>\n<section>\n<h2 class=\"section-heading\">Session Activity</h2>\n<p class=\"section-copy\">Only steps with owner-visible activity are listed here so launches with long idle spans stay readable.</p>\n<div class=\"activity-list\">\n",
        );

        for activity_entry in &session_activity_entries {
            let step_status = if activity_entry.completed_frame_publication_count > 0 {
                format!(
                    "Published {} frame{} {} during this step.",
                    activity_entry.completed_frame_publication_count,
                    plural_suffix(activity_entry.completed_frame_publication_count),
                    format_html_viewer_frame_range(activity_entry.first_frame_index, activity_entry.last_frame_index)
                )
            } else if activity_entry.blocked_joybus_wait_count > 0 {
                format!(
                    "Blocked on JoyBus host work {} time{} during this step.",
                    activity_entry.blocked_joybus_wait_count,
                    plural_suffix(activity_entry.blocked_joybus_wait_count)
                )
            } else {
                "Owner-driven state changed without publishing a completed frame.".to_owned()
            };
            let input_update_summary_html = format_html_viewer_input_update_summary_html(&activity_entry.input_update_details);

            let _ = write!(
                html_document,
                "<article class=\"activity-entry\"><div class=\"activity-entry__header\"><h3 class=\"activity-entry__title\">Step {}</h3><div class=\"activity-entry__tag\">Active</div></div><p class=\"activity-entry__status\">{}</p>{}<div class=\"activity-entry__counts\"><div class=\"activity-entry__count\"><span class=\"activity-entry__count-label\">Program updates</span><span class=\"activity-entry__count-value\">{}</span></div><div class=\"activity-entry__count\"><span class=\"activity-entry__count-label\">Input updates</span><span class=\"activity-entry__count-value\">{}</span></div><div class=\"activity-entry__count\"><span class=\"activity-entry__count-label\">JoyBus modes</span><span class=\"activity-entry__count-value\">{}</span></div><div class=\"activity-entry__count\"><span class=\"activity-entry__count-label\">JoyBus host transfers</span><span class=\"activity-entry__count-value\">{}</span></div><div class=\"activity-entry__count\"><span class=\"activity-entry__count-label\">JoyBus packets</span><span class=\"activity-entry__count-value\">{}</span></div><div class=\"activity-entry__count\"><span class=\"activity-entry__count-label\">Blocked waits</span><span class=\"activity-entry__count-value\">{}</span></div><div class=\"activity-entry__count\"><span class=\"activity-entry__count-label\">Serviced JoyBus commands</span><span class=\"activity-entry__count-value\">{}</span></div><div class=\"activity-entry__count\"><span class=\"activity-entry__count-label\">Published frames</span><span class=\"activity-entry__count-value\">{}</span></div></div></article>\n",
                activity_entry.session_step_index,
                escape_html_text(&step_status),
                input_update_summary_html,
                activity_entry.applied_program_update_count,
                activity_entry.applied_input_update_count,
                activity_entry.applied_joybus_mode_update_count,
                activity_entry.applied_joybus_host_transfer_update_count,
                activity_entry.applied_joybus_packet_update_count,
                activity_entry.blocked_joybus_wait_count,
                activity_entry.serviced_joybus_command_count,
                activity_entry.completed_frame_publication_count,
            );
        }

        html_document.push_str("</div>\n");
    }

    html_document.push_str("</section>\n<script>\nconst consoleFrames = [\n");

    for (console_card_index, console_card) in console_cards.iter().enumerate() {
        if console_card_index > 0 {
            html_document.push_str(",\n");
        }

        let _ = write!(
            html_document,
            "{{consoleIndex:{},width:{},height:{},pixels:new Uint8ClampedArray([",
            console_card.console_index, GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT, GBA_VISIBLE_SCANLINE_COUNT
        );

        for (pixel_index, pixel_byte) in console_card.rgba_bytes.iter().enumerate() {
            if pixel_index > 0 {
                html_document.push(',');
            }
            let _ = write!(html_document, "{pixel_byte}");
        }

        html_document.push_str("])}");
    }

    html_document.push_str(
        "\n];\nfor (const consoleFrame of consoleFrames) {\n  const canvas = document.getElementById(`console-canvas-${consoleFrame.consoleIndex}`);\n  if (!canvas) {\n    continue;\n  }\n\n  const context = canvas.getContext('2d');\n  if (!context) {\n    continue;\n  }\n\n  context.imageSmoothingEnabled = false;\n  const imageData = new ImageData(consoleFrame.pixels, consoleFrame.width, consoleFrame.height);\n  context.putImageData(imageData, 0, 0);\n}\n</script>\n</main>\n</body>\n</html>\n",
    );

    html_document
}

#[derive(Clone)]
struct HtmlViewerSessionActivityEntry {
    session_step_index: usize,
    applied_program_update_count: usize,
    applied_input_update_count: usize,
    input_update_details: Vec<String>,
    applied_joybus_mode_update_count: usize,
    applied_joybus_host_transfer_update_count: usize,
    applied_joybus_packet_update_count: usize,
    blocked_joybus_wait_count: usize,
    serviced_joybus_command_count: usize,
    completed_frame_publication_count: usize,
    first_frame_index: Option<u64>,
    last_frame_index: Option<u64>,
}

impl HtmlViewerSessionActivityEntry {
    fn from_session_step_view(
        session_step_index: usize,
        session_step_view: crate::headless_gba_linked_session_session_step_view::HeadlessGbaLinkedSessionSessionStepView<'_>,
    ) -> Self {
        let blocked_joybus_wait_count = session_step_view.blocked_joybus_host_work_reports().len();
        let serviced_joybus_command_count = session_step_view
            .blocked_joybus_host_work_reports()
            .iter()
            .map(|blocked_joybus_host_work_report| blocked_joybus_host_work_report.serviced_joybus_commands().len())
            .sum();
        Self {
            session_step_index,
            applied_program_update_count: session_step_view.applied_program_updates().len(),
            applied_input_update_count: session_step_view.applied_input_updates().len(),
            input_update_details: session_step_view
                .applied_input_updates()
                .iter()
                .map(format_html_viewer_input_update_detail)
                .collect(),
            applied_joybus_mode_update_count: session_step_view.applied_joybus_mode_updates().len(),
            applied_joybus_host_transfer_update_count: session_step_view.applied_joybus_host_transfer_updates().len(),
            applied_joybus_packet_update_count: session_step_view.applied_joybus_packet_updates().len(),
            blocked_joybus_wait_count,
            serviced_joybus_command_count,
            completed_frame_publication_count: session_step_view.completed_frame_publication_count(),
            first_frame_index: session_step_view.first_frame_index(),
            last_frame_index: session_step_view.last_frame_index(),
        }
    }

    const fn has_visible_activity(&self) -> bool {
        self.applied_program_update_count > 0
            || self.applied_input_update_count > 0
            || self.applied_joybus_mode_update_count > 0
            || self.applied_joybus_host_transfer_update_count > 0
            || self.applied_joybus_packet_update_count > 0
            || self.blocked_joybus_wait_count > 0
            || self.serviced_joybus_command_count > 0
            || self.completed_frame_publication_count > 0
    }
}

fn build_html_viewer_session_activity_entries(run_outcome: &HeadlessGbaLinkedSessionRunOutcome) -> Vec<HtmlViewerSessionActivityEntry> {
    run_outcome
        .session_step_views()
        .enumerate()
        .map(|(session_step_index, session_step_view)| HtmlViewerSessionActivityEntry::from_session_step_view(session_step_index, session_step_view))
        .filter(HtmlViewerSessionActivityEntry::has_visible_activity)
        .collect()
}

fn format_html_viewer_input_update_summary_html(input_update_details: &[String]) -> String {
    if input_update_details.is_empty() {
        return String::new();
    }

    format!(
        "<p class=\"activity-entry__status\">Input details: {}</p>",
        escape_html_text(&input_update_details.join(" | "))
    )
}

fn format_html_viewer_input_update_detail(
    applied_input_update: &crate::headless_gba_linked_session_applied_input_update::HeadlessGbaLinkedSessionAppliedInputUpdate
) -> String {
    let keypad_irq_status = if applied_input_update.keypad_irq_requested() {
        "requested"
    } else {
        "not requested"
    };

    format!(
        "Console {}: {} (0x{:04X}, keypad IRQ {}).",
        applied_input_update.console_index(),
        format_pressed_keys_labels(applied_input_update.pressed_keys_mask()),
        applied_input_update.pressed_keys_mask(),
        keypad_irq_status,
    )
}

fn format_html_viewer_termination_label(termination: HeadlessGbaLinkedSessionRunTermination) -> &'static str {
    match termination {
        HeadlessGbaLinkedSessionRunTermination::CompletedFrameTargetReached => "Completed frame target reached",
        HeadlessGbaLinkedSessionRunTermination::VisibleFrameTargetReached => "Visible frame target reached",
        HeadlessGbaLinkedSessionRunTermination::SessionStepTargetReached => "Session step target reached",
        HeadlessGbaLinkedSessionRunTermination::JoybusHostWorkTargetReached => "JoyBus host-work target reached",
        HeadlessGbaLinkedSessionRunTermination::MaxSessionStepCountReached => "Max session step count reached",
    }
}

fn format_html_viewer_frame_range(
    first_frame_index: Option<u64>,
    last_frame_index: Option<u64>,
) -> String {
    match (first_frame_index, last_frame_index) {
        (Some(first_frame_index), Some(last_frame_index)) if first_frame_index == last_frame_index => {
            format!("(frame {first_frame_index})")
        }
        (Some(first_frame_index), Some(last_frame_index)) => format!("(frames {first_frame_index}-{last_frame_index})"),
        _ => "(frame range unknown)".to_owned(),
    }
}

const fn plural_suffix(item_count: usize) -> &'static str {
    if item_count == 1 { "" } else { "s" }
}

fn escape_html_text(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use common_types::FrameIndex;
    use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};
    use emulation_gba_loader::GbaProgramLoadReport;
    use emulation_gba_machine::{GbaMachineBootPath, GbaMachineCompletedFrame, GbaMachineDisplayState, GbaMachineVisibleFrame};
    use emulation_session_orchestrator::{
        GbaLinkedSessionBlockedJoybusHostWorkBatch, GbaLinkedSessionCompletedFramePublication, GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest,
        GbaLinkedSessionJoybusHostCommandRequest, GbaLinkedSessionServicedJoybusHostCommand,
    };
    use emulation_session_types::SessionId;
    use emulation_session_types::{ConsoleHandle, ConsoleKind};

    use super::write_gba_linked_session_html_viewer;
    use crate::headless_gba_linked_session_applied_input_update::HeadlessGbaLinkedSessionAppliedInputUpdate;
    use crate::headless_gba_linked_session_applied_joybus_host_transfer_update::{
        HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate,
    };
    use crate::headless_gba_linked_session_applied_joybus_packet_update::{
        HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate,
    };
    use crate::headless_gba_linked_session_driver_reporting::HeadlessGbaLinkedSessionRunReport;
    use crate::headless_gba_linked_session_machine_media_snapshot::HeadlessGbaLinkedSessionMachineMediaSnapshot;
    use crate::headless_gba_linked_session_owner_step_results::HeadlessGbaLinkedSessionOwnerStepResults;
    use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;
    use crate::headless_gba_linked_session_run_outcome::HeadlessGbaLinkedSessionRunTermination;
    use crate::headless_gba_linked_session_runner::HeadlessGbaLinkedSessionRunOutcome;
    use crate::headless_gba_linked_session_runner::{HeadlessGbaLinkedSessionRunConfiguration, run_gba_linked_session_on_emulation_thread};

    #[test]
    fn html_viewer_writer_renders_multiple_console_canvases_from_published_frames() {
        let run_outcome = run_gba_linked_session_on_emulation_thread(HeadlessGbaLinkedSessionRunConfiguration::default().with_machine_count(2)).unwrap();
        let output_file_path = create_temporary_output_file_path("multi-console-viewer");

        write_gba_linked_session_html_viewer(&output_file_path, &run_outcome, &[]).unwrap();

        let html_document = fs::read_to_string(&output_file_path).unwrap();
        assert!(html_document.contains("data-console-count=\"2\""));
        assert!(html_document.contains("console-canvas-0"));
        assert!(html_document.contains("console-canvas-1"));
        assert!(html_document.contains("Uint8ClampedArray(["));

        fs::remove_file(output_file_path).unwrap();
    }

    #[test]
    fn html_viewer_writer_keeps_blank_console_cards_when_no_frame_was_published() {
        let run_outcome = run_gba_linked_session_on_emulation_thread(
            HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_machine_count(3)
                .with_target_completed_frame_publication_count(0),
        )
        .unwrap();
        let output_file_path = create_temporary_output_file_path("blank-console-viewer");

        write_gba_linked_session_html_viewer(&output_file_path, &run_outcome, &[]).unwrap();

        let html_document = fs::read_to_string(&output_file_path).unwrap();
        assert!(html_document.contains("data-console-count=\"3\""));
        assert!(html_document.contains("No completed frame published yet for this console."));
        assert!(html_document.contains("console-canvas-2"));

        fs::remove_file(output_file_path).unwrap();
    }

    #[test]
    fn html_viewer_writer_surfaces_owner_provided_media_provenance_and_rom_path() {
        let output_file_path = create_temporary_output_file_path("owner-provided-media-viewer");
        let run_outcome = build_test_run_outcome(
            Some(GbaProgramLoadReport::new(GbaMachineBootPath::SkipBios, None, None)),
            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
            Some("C:/roms/owner-test.gba"),
            HeadlessGbaLinkedSessionOwnerStepResults::default(),
        );

        write_gba_linked_session_html_viewer(&output_file_path, &run_outcome, &[]).unwrap();

        let html_document = fs::read_to_string(&output_file_path).unwrap();
        assert!(html_document.contains("console-card__meta-label\">Provenance</span><span class=\"console-card__meta-value\">Owner provided</span>"));
        assert!(html_document.contains("console-card__meta-label\">ROM Path</span><span class=\"console-card__meta-value\">C:/roms/owner-test.gba</span>"));

        fs::remove_file(output_file_path).unwrap();
    }

    #[test]
    fn html_viewer_writer_surfaces_synthesized_bootstrap_provenance_without_a_rom_path() {
        let output_file_path = create_temporary_output_file_path("synthesized-bootstrap-viewer");
        let run_outcome = build_test_run_outcome(
            Some(GbaProgramLoadReport::new(GbaMachineBootPath::Multiboot, None, None)),
            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::SynthesizedGameBoyPlayerJoybusBootstrap),
            None,
            HeadlessGbaLinkedSessionOwnerStepResults::default(),
        );

        write_gba_linked_session_html_viewer(&output_file_path, &run_outcome, &[]).unwrap();

        let html_document = fs::read_to_string(&output_file_path).unwrap();
        assert!(
            html_document
                .contains("console-card__meta-label\">Provenance</span><span class=\"console-card__meta-value\">Synthesized GBP JoyBus bootstrap</span>")
        );
        assert!(html_document.contains("console-card__meta-label\">ROM Path</span><span class=\"console-card__meta-value\">none</span>"));

        fs::remove_file(output_file_path).unwrap();
    }

    #[test]
    fn html_viewer_writer_surfaces_final_pressed_keys_and_last_input_step_per_console() {
        let output_file_path = create_temporary_output_file_path("final-input-state-viewer");
        let run_outcome = build_test_run_outcome(
            Some(GbaProgramLoadReport::new(GbaMachineBootPath::SkipBios, None, None)),
            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
            Some("C:/roms/input-test.gba"),
            HeadlessGbaLinkedSessionOwnerStepResults {
                applied_input_updates: vec![
                    HeadlessGbaLinkedSessionAppliedInputUpdate::new(0, 0, 0x0001, false),
                    HeadlessGbaLinkedSessionAppliedInputUpdate::new(4, 0, 0x0009, true),
                ],
                ..HeadlessGbaLinkedSessionOwnerStepResults::default()
            },
        );

        write_gba_linked_session_html_viewer(&output_file_path, &run_outcome, &[]).unwrap();

        let html_document = fs::read_to_string(&output_file_path).unwrap();
        assert!(html_document.contains("console-card__meta-label\">Pressed Keys</span><span class=\"console-card__meta-value\">A+START</span>"));
        assert!(html_document.contains("console-card__meta-label\">Last Input Step</span><span class=\"console-card__meta-value\">4</span>"));

        fs::remove_file(output_file_path).unwrap();
    }

    #[test]
    fn html_viewer_writer_surfaces_final_display_state_per_console() {
        let output_file_path = create_temporary_output_file_path("final-display-state-viewer");
        let run_outcome = build_test_run_outcome_with_snapshot(
            HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
                Some(GbaProgramLoadReport::new(GbaMachineBootPath::SkipBios, None, None)),
                Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
                Some("C:/roms/display-test.gba".to_owned()),
            )
            .with_display_state(Some(GbaMachineDisplayState::new(
                0x0404, 0x1234, 77, 0x03E0, 4, true, false, false, false, true, false, true, false, false, false,
            ))),
            HeadlessGbaLinkedSessionOwnerStepResults::default(),
        );

        write_gba_linked_session_html_viewer(&output_file_path, &run_outcome, &[]).unwrap();

        let html_document = fs::read_to_string(&output_file_path).unwrap();
        assert!(html_document.contains("console-card__meta-label\">Display</span><span class=\"console-card__meta-value\">Mode 4, frame 1, unblanked</span>"));
        assert!(html_document.contains(
            "console-card__meta-label\">Display Status</span><span class=\"console-card__meta-value\">VCOUNT 77, DISPSTAT 0x1234, backdrop 0x03E0</span>"
        ));

        fs::remove_file(output_file_path).unwrap();
    }

    #[test]
    fn html_viewer_writer_surfaces_final_runtime_state_per_console() {
        let output_file_path = create_temporary_output_file_path("final-runtime-state-viewer");
        let run_outcome = build_test_run_outcome_with_snapshot(
            HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
                Some(GbaProgramLoadReport::new(GbaMachineBootPath::SkipBios, None, None)),
                Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
                Some("C:/roms/runtime-test.gba".to_owned()),
            )
            .with_runtime_state(Some(emulation_gba_machine::GbaMachineRuntimeState::new(
                true,
                Some(0x081D_A6C4),
                emulation_arm_core::ArmExecutionMode::Thumb,
                emulation_arm_core::ArmPrivilegeMode::System,
                false,
                Some(emulation_gba_machine::GbaMachineLowPowerState::Halt),
                Some(0x0001),
                0x0008,
                0x0300_004C,
                0x00,
                0x0000_0000,
                0x0000_0000,
                0x0000_0000,
                0x0000_0000,
                0x0000,
                0x0001,
                0x2001,
                0x0001,
                0x01,
            ))),
            HeadlessGbaLinkedSessionOwnerStepResults::default(),
        );

        write_gba_linked_session_html_viewer(&output_file_path, &run_outcome, &[]).unwrap();

        let html_document = fs::read_to_string(&output_file_path).unwrap();
        assert!(html_document.contains("console-card__meta-label\">CPU / IRQ</span>"));
        assert!(html_document.contains(
            "console-card__meta-label\">CPU / IRQ</span><span class=\"console-card__meta-value\">cpu(exec=1,pc=0x081DA6C4,mode=Thumb,priv=System,irq_disabled=0,low_power=Halt,pending_intr_wait=0x0001) irq(ime=0x0001,ie=0x2001,if=0x0001,postflg=0x01) no_bios_irq(ack=0x0008,handler=0x0300004C)</span>"
        ));

        fs::remove_file(output_file_path).unwrap();
    }

    #[test]
    fn html_viewer_writer_surfaces_recent_hle_interrupt_history_per_console() {
        let output_file_path = create_temporary_output_file_path("final-hle-history-viewer");
        let run_outcome = build_test_run_outcome_with_snapshot(
            HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
                Some(GbaProgramLoadReport::new(GbaMachineBootPath::SkipBios, None, None)),
                Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
                Some("C:/roms/hle-test.gba".to_owned()),
            )
            .with_recent_hle_software_interrupt_state(Some(emulation_gba_machine::GbaMachineRecentHleSoftwareInterruptState::new(vec![
                emulation_gba_machine::GbaMachineRecentHleSoftwareInterruptEntry::new(
                    emulation_arm_core::ArmExecutionMode::Thumb,
                    0x081D_A6C2,
                    53,
                    "VBlankIntrWait",
                ),
            ]))),
            HeadlessGbaLinkedSessionOwnerStepResults::default(),
        );

        write_gba_linked_session_html_viewer(&output_file_path, &run_outcome, &[]).unwrap();

        let html_document = fs::read_to_string(&output_file_path).unwrap();
        assert!(html_document.contains("console-card__meta-label\">Recent HLE</span>"));
        assert!(
            html_document
                .contains("console-card__meta-label\">Recent HLE</span><span class=\"console-card__meta-value\">Thumb@0x081DA6C2:VBlankIntrWait(x53)</span>")
        );

        fs::remove_file(output_file_path).unwrap();
    }

    #[test]
    fn html_viewer_writer_surfaces_final_joybus_activity_and_last_joybus_step_per_console() {
        let output_file_path = create_temporary_output_file_path("final-joybus-state-viewer");
        let run_outcome = build_test_run_outcome(
            Some(GbaProgramLoadReport::new(GbaMachineBootPath::Multiboot, None, None)),
            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::SynthesizedGameBoyPlayerJoybusBootstrap),
            None,
            HeadlessGbaLinkedSessionOwnerStepResults {
                applied_joybus_host_transfer_updates: vec![HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate::from(
                    HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate::new(2, 0, 0x0040, 0x0038, 0x1122_3344),
                )],
                applied_joybus_packet_updates: vec![HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate::from(
                    HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate::new(
                        5,
                        0,
                        GbaGameBoyPlayerJoybusCommand::Transfer,
                        GbaGameBoyPlayerJoybusResponse::TransferData {
                            transmit_data: 0x5566_7788,
                            status: 0x38,
                        },
                    ),
                )],
                ..HeadlessGbaLinkedSessionOwnerStepResults::default()
            },
        );

        write_gba_linked_session_html_viewer(&output_file_path, &run_outcome, &[]).unwrap();

        let html_document = fs::read_to_string(&output_file_path).unwrap();
        assert!(
            html_document.contains(
                "console-card__meta-label\">JoyBus</span><span class=\"console-card__meta-value\">Transfer -&gt; TransferData(0x55667788,0x38)</span>"
            )
        );
        assert!(html_document.contains("console-card__meta-label\">Last JoyBus Step</span><span class=\"console-card__meta-value\">5</span>"));

        fs::remove_file(output_file_path).unwrap();
    }

    #[test]
    fn html_viewer_writer_surfaces_final_cartridge_hardware_state_per_console() {
        let output_file_path = create_temporary_output_file_path("final-cartridge-hardware-viewer");
        let run_outcome = build_test_run_outcome_with_snapshot(
            HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
                Some(GbaProgramLoadReport::new(GbaMachineBootPath::SkipBios, None, None)),
                Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
                Some("C:/roms/eeprom-test.gba".to_owned()),
            )
            .with_cartridge_hardware_snapshot(Some(
                crate::headless_gba_linked_session_machine_media_snapshot::HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(
                    false, false, false, false, false, false, false, 0, 0, 0, false, 0, 0, 0, 0, false,
                )
                .with_eeprom_state(Some(emulation_gba_machine::GbaCartridgeEepromState::new(
                    emulation_gba_machine::GbaCartridgeEepromCommandState::ReadPending,
                    true,
                    113_000,
                    0,
                    0x0000_00C0,
                    0x0000_0100,
                    512,
                ))),
            )),
            HeadlessGbaLinkedSessionOwnerStepResults::default(),
        );

        write_gba_linked_session_html_viewer(&output_file_path, &run_outcome, &[]).unwrap();

        let html_document = fs::read_to_string(&output_file_path).unwrap();
        assert!(html_document.contains(
            "console-card__meta-label\">Cartridge HW</span><span class=\"console-card__meta-value\">eeprom=(cmd=ReadPending,busy=1,settle=113000,read_bits_remaining=0,read_bit_addr=0x000000C0,write_bit_addr=0x00000100,size=512B)</span>"
        ));

        fs::remove_file(output_file_path).unwrap();
    }

    #[test]
    fn html_viewer_writer_surfaces_latest_save_writeback_per_console_and_prefers_final_exports() {
        let output_file_path = create_temporary_output_file_path("final-save-writeback-viewer");
        let run_outcome = build_test_run_outcome(
            Some(GbaProgramLoadReport::new(GbaMachineBootPath::SkipBios, None, None)),
            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
            Some("C:/roms/save-test.gba"),
            HeadlessGbaLinkedSessionOwnerStepResults::default(),
        );
        let writeback_reports = vec![
            crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackReport::new(
                0,
                Some(3),
                HeadlessGbaLinkedSessionMachineMediaSnapshot::default(),
                "C:/captures/before-replace.sav".to_owned(),
                0x8000,
            ),
            crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackReport::new(
                0,
                None,
                HeadlessGbaLinkedSessionMachineMediaSnapshot::default(),
                "C:/captures/final-export.sav".to_owned(),
                0x8010,
            ),
        ];

        write_gba_linked_session_html_viewer(&output_file_path, &run_outcome, &writeback_reports).unwrap();

        let html_document = fs::read_to_string(&output_file_path).unwrap();
        assert!(html_document.contains(
            "console-card__meta-label\">Save Writeback</span><span class=\"console-card__meta-value\">32784 bytes -&gt; C:/captures/final-export.sav</span>"
        ));
        assert!(html_document.contains("console-card__meta-label\">Last Save Step</span><span class=\"console-card__meta-value\">final</span>"));

        fs::remove_file(output_file_path).unwrap();
    }

    #[test]
    fn html_viewer_writer_surfaces_run_summary_and_active_session_steps() {
        let output_file_path = create_temporary_output_file_path("session-activity-viewer");
        let session_id = SessionId(611);
        let run_outcome = build_test_run_outcome_with_report(
            Some(GbaProgramLoadReport::new(GbaMachineBootPath::SkipBios, None, None)),
            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
            Some("C:/roms/history-test.gba"),
            HeadlessGbaLinkedSessionOwnerStepResults {
                applied_input_updates: vec![HeadlessGbaLinkedSessionAppliedInputUpdate::new(
                    1, 0, 0x0001, false,
                )],
                ..HeadlessGbaLinkedSessionOwnerStepResults::default()
            },
            build_test_run_report_with_activity(session_id),
            crate::headless_gba_linked_session_run_outcome::HeadlessGbaLinkedSessionRunTermination::SessionStepTargetReached,
        );

        write_gba_linked_session_html_viewer(&output_file_path, &run_outcome, &[]).unwrap();

        let html_document = fs::read_to_string(&output_file_path).unwrap();
        assert!(html_document.contains("Completion target reached</span>"));
        assert!(html_document.contains(">yes<"));
        assert!(html_document.contains("Termination</span>"));
        assert!(html_document.contains("Session step target reached"));
        assert!(html_document.contains("Blocked JoyBus waits</span>"));
        assert!(html_document.contains("Serviced JoyBus commands</span>"));
        assert!(html_document.contains("Session Activity"));
        assert!(html_document.contains("Step 0"));
        assert!(html_document.contains("Step 1"));
        assert!(html_document.contains("Program updates</span><span class=\"activity-entry__count-value\">0</span>"));
        assert!(html_document.contains("Input updates</span><span class=\"activity-entry__count-value\">1</span>"));
        assert!(html_document.contains("Input details: Console 0: A (0x0001, keypad IRQ not requested)."));
        assert!(html_document.contains("Published frames</span><span class=\"activity-entry__count-value\">2</span>"));

        fs::remove_file(output_file_path).unwrap();
    }

    #[test]
    fn html_viewer_writer_describes_frame_ranges_for_multi_handoff_activity_steps() {
        let output_file_path = create_temporary_output_file_path("session-activity-frame-range-viewer");
        let session_id = SessionId(612);
        let run_outcome = build_test_run_outcome_with_report(
            Some(GbaProgramLoadReport::new(GbaMachineBootPath::SkipBios, None, None)),
            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
            Some("C:/roms/history-test.gba"),
            HeadlessGbaLinkedSessionOwnerStepResults::default(),
            build_test_run_report_with_multi_handoff_activity(session_id),
            crate::headless_gba_linked_session_run_outcome::HeadlessGbaLinkedSessionRunTermination::SessionStepTargetReached,
        );

        write_gba_linked_session_html_viewer(&output_file_path, &run_outcome, &[]).unwrap();

        let html_document = fs::read_to_string(&output_file_path).unwrap();
        assert!(html_document.contains("Published 3 frames (frames 2-4) during this step."));

        fs::remove_file(output_file_path).unwrap();
    }

    fn create_temporary_output_file_path(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        std::env::temp_dir().join(format!("dolrus-app-headless-{test_name}-{}-{unique_suffix}.html", std::process::id()))
    }

    fn build_test_run_outcome(
        machine_load_report: Option<GbaProgramLoadReport>,
        machine_media_provenance: Option<HeadlessGbaLinkedSessionProgramMediaProvenance>,
        cartridge_rom_source_path: Option<&str>,
        owner_step_results: HeadlessGbaLinkedSessionOwnerStepResults,
    ) -> HeadlessGbaLinkedSessionRunOutcome {
        build_test_run_outcome_with_snapshot(
            HeadlessGbaLinkedSessionMachineMediaSnapshot::new(machine_load_report, machine_media_provenance, cartridge_rom_source_path.map(str::to_owned)),
            owner_step_results,
        )
    }

    fn build_test_run_outcome_with_snapshot(
        final_machine_media_snapshot: HeadlessGbaLinkedSessionMachineMediaSnapshot,
        owner_step_results: HeadlessGbaLinkedSessionOwnerStepResults,
    ) -> HeadlessGbaLinkedSessionRunOutcome {
        HeadlessGbaLinkedSessionRunOutcome::new(
            SessionId(301),
            1,
            vec![HeadlessGbaLinkedSessionMachineMediaSnapshot::default()],
            vec![final_machine_media_snapshot],
            vec![None],
            owner_step_results,
            HeadlessGbaLinkedSessionRunReport::default(),
            HeadlessGbaLinkedSessionRunTermination::SessionStepTargetReached,
        )
    }

    fn build_test_run_outcome_with_report(
        machine_load_report: Option<GbaProgramLoadReport>,
        machine_media_provenance: Option<HeadlessGbaLinkedSessionProgramMediaProvenance>,
        cartridge_rom_source_path: Option<&str>,
        owner_step_results: HeadlessGbaLinkedSessionOwnerStepResults,
        run_report: HeadlessGbaLinkedSessionRunReport,
        termination: HeadlessGbaLinkedSessionRunTermination,
    ) -> HeadlessGbaLinkedSessionRunOutcome {
        HeadlessGbaLinkedSessionRunOutcome::new(
            SessionId(301),
            1,
            vec![HeadlessGbaLinkedSessionMachineMediaSnapshot::default()],
            vec![HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
                machine_load_report,
                machine_media_provenance,
                cartridge_rom_source_path.map(str::to_owned),
            )],
            vec![None],
            owner_step_results,
            run_report,
            termination,
        )
    }

    fn build_test_run_report_with_activity(session_id: SessionId) -> HeadlessGbaLinkedSessionRunReport {
        let console_handle = ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance);
        let transfer_request = GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest::from_pending_command(
            console_handle,
            emulation_gba_link::GbaGameBoyPlayerPendingJoybusHostCommand::new(GbaGameBoyPlayerJoybusCommand::Transfer, 0x0040, 0x0038, 0x1122_3344),
        );
        let mut run_report = HeadlessGbaLinkedSessionRunReport::default();
        run_report.record_blocked_joybus_host_work_batch(
            0,
            GbaLinkedSessionBlockedJoybusHostWorkBatch::new(
                vec![GbaLinkedSessionJoybusHostCommandRequest::from(transfer_request)],
                vec![GbaLinkedSessionServicedJoybusHostCommand::game_boy_player(
                    transfer_request,
                    GbaGameBoyPlayerJoybusResponse::TransferData {
                        transmit_data: 0x1122_3344,
                        status: 0x38,
                    },
                )],
            ),
        );
        run_report.record_completed_frame_publication_batch(Some(0), build_completed_frame_publications(session_id, 2));
        run_report.record_session_step();
        run_report.record_session_step();
        run_report
    }

    fn build_test_run_report_with_multi_handoff_activity(session_id: SessionId) -> HeadlessGbaLinkedSessionRunReport {
        let mut run_report = HeadlessGbaLinkedSessionRunReport::default();
        run_report.record_completed_frame_publication_batch(Some(0), vec![build_completed_frame_publication(session_id, 3, 4)]);
        run_report.record_session_step();
        run_report
    }

    fn build_completed_frame_publications(
        session_id: SessionId,
        completed_frame_publication_count: usize,
    ) -> Vec<GbaLinkedSessionCompletedFramePublication> {
        let console_handle = ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance);
        (0..completed_frame_publication_count)
            .map(|_| build_completed_frame_publication_for_console(console_handle, 1, 0))
            .collect()
    }

    fn build_completed_frame_publication(
        session_id: SessionId,
        completed_frame_handoff_count: u32,
        frame_index: u64,
    ) -> GbaLinkedSessionCompletedFramePublication {
        let console_handle = ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance);
        build_completed_frame_publication_for_console(console_handle, completed_frame_handoff_count, frame_index)
    }

    fn build_completed_frame_publication_for_console(
        console_handle: ConsoleHandle,
        completed_frame_handoff_count: u32,
        frame_index: u64,
    ) -> GbaLinkedSessionCompletedFramePublication {
        GbaLinkedSessionCompletedFramePublication::new(
            console_handle,
            completed_frame_handoff_count,
            GbaMachineCompletedFrame::new(FrameIndex(frame_index), GbaMachineVisibleFrame::default()),
        )
    }
}
