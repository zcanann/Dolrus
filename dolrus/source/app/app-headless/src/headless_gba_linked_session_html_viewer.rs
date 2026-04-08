use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use common_errors::DolrusError;
use emulation_gba_loader::{GbaCartridgeLoadMetadata, GbaProgramLoadReport};
use emulation_gba_machine::{GbaMachineBootPath, GbaMachineVisibleFrame};
use emulation_session_orchestrator::GbaLinkedSessionCompletedFramePublication;

use crate::headless_gba_linked_session_runner::HeadlessGbaLinkedSessionRunOutcome;

const GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT: usize = GbaMachineVisibleFrame::VISIBLE_HORIZONTAL_PIXEL_COUNT;
const GBA_VISIBLE_SCANLINE_COUNT: usize = GbaMachineVisibleFrame::VISIBLE_SCANLINE_COUNT;

pub(crate) fn write_gba_linked_session_html_viewer(
    output_file_path: &Path,
    run_outcome: &HeadlessGbaLinkedSessionRunOutcome,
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

    let html_document = build_gba_linked_session_html_viewer_document(run_outcome);
    fs::write(output_file_path, html_document).map_err(|error| {
        DolrusError::new(format!(
            "app-headless could not write the HTML viewer output file '{}': {error}",
            output_file_path.display()
        ))
    })
}

fn build_gba_linked_session_html_viewer_document(run_outcome: &HeadlessGbaLinkedSessionRunOutcome) -> String {
    let console_cards = build_console_cards(run_outcome);
    let mut html_document = String::new();

    html_document.push_str(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>Dolrus GBA Session Viewer</title>\n<style>\n:root {\n  color-scheme: light;\n  --page-background: #f4efe2;\n  --panel-background: rgba(255, 250, 241, 0.95);\n  --panel-border: #d7c8ad;\n  --panel-shadow: rgba(58, 41, 20, 0.14);\n  --ink-strong: #23180d;\n  --ink-soft: #6f5d49;\n  --accent: #a24b2a;\n  --accent-soft: #f0d4b6;\n}\n* {\n  box-sizing: border-box;\n}\nbody {\n  margin: 0;\n  min-height: 100vh;\n  font-family: Georgia, \"Palatino Linotype\", serif;\n  color: var(--ink-strong);\n  background:\n    radial-gradient(circle at top left, rgba(223, 182, 138, 0.55), transparent 32%),\n    radial-gradient(circle at top right, rgba(156, 83, 45, 0.2), transparent 26%),\n    linear-gradient(180deg, #fbf5e8 0%, var(--page-background) 100%);\n}\nmain {\n  width: min(1500px, calc(100vw - 32px));\n  margin: 0 auto;\n  padding: 32px 0 48px;\n}\nheader {\n  margin-bottom: 24px;\n}\nh1 {\n  margin: 0;\n  font-size: clamp(2rem, 3vw, 3.4rem);\n  line-height: 1;\n}\nheader p {\n  margin: 10px 0 0;\n  max-width: 72ch;\n  color: var(--ink-soft);\n  font-size: 1rem;\n}\n.viewer-summary {\n  display: grid;\n  grid-template-columns: repeat(auto-fit, minmax(170px, 1fr));\n  gap: 12px;\n  margin: 24px 0;\n}\n.summary-card,\n.console-card {\n  background: var(--panel-background);\n  border: 1px solid var(--panel-border);\n  border-radius: 18px;\n  box-shadow: 0 18px 42px -28px var(--panel-shadow);\n}\n.summary-card {\n  padding: 16px 18px;\n}\n.summary-card strong {\n  display: block;\n  font-size: 1.5rem;\n}\n.summary-card span {\n  color: var(--ink-soft);\n  font-size: 0.95rem;\n}\n.console-grid {\n  display: grid;\n  grid-template-columns: repeat(auto-fit, minmax(320px, 1fr));\n  gap: 18px;\n}\n.console-card {\n  padding: 16px;\n}\n.console-card__header {\n  display: flex;\n  align-items: start;\n  justify-content: space-between;\n  gap: 12px;\n  margin-bottom: 12px;\n}\n.console-card__title {\n  margin: 0;\n  font-size: 1.2rem;\n}\n.console-card__badge {\n  white-space: nowrap;\n  padding: 6px 10px;\n  border-radius: 999px;\n  background: var(--accent-soft);\n  color: var(--accent);\n  font-size: 0.82rem;\n  font-weight: 700;\n  letter-spacing: 0.04em;\n  text-transform: uppercase;\n}\n.console-card__frame {\n  width: 100%;\n  aspect-ratio: 3 / 2;\n  border-radius: 12px;\n  border: 1px solid rgba(35, 24, 13, 0.12);\n  background: linear-gradient(180deg, #1f1a16, #090807);\n  image-rendering: pixelated;\n  image-rendering: crisp-edges;\n}\n.console-card__meta {\n  display: grid;\n  grid-template-columns: repeat(auto-fit, minmax(140px, 1fr));\n  gap: 10px;\n  margin-top: 14px;\n}\n.console-card__meta-block {\n  padding: 10px 12px;\n  border-radius: 12px;\n  background: rgba(255, 246, 232, 0.85);\n  border: 1px solid rgba(162, 75, 42, 0.12);\n}\n.console-card__meta-label {\n  display: block;\n  margin-bottom: 4px;\n  color: var(--ink-soft);\n  font-size: 0.78rem;\n  text-transform: uppercase;\n  letter-spacing: 0.06em;\n}\n.console-card__meta-value {\n  font-size: 0.95rem;\n  word-break: break-word;\n}\n.console-card__status {\n  margin: 12px 0 0;\n  color: var(--ink-soft);\n  font-size: 0.92rem;\n}\n@media (max-width: 640px) {\n  main {\n    width: min(100vw - 20px, 1500px);\n    padding-top: 20px;\n  }\n\n  .console-grid {\n    grid-template-columns: 1fr;\n  }\n}\n</style>\n</head>\n<body>\n<main>\n<header>\n<h1>Dolrus GBA Session Viewer</h1>\n<p>Rendered from actual frame publications captured by the owner-facing linked-session app path. The layout automatically expands to any configured console count so one viewer can inspect a whole lab.</p>\n</header>\n",
    );

    let first_frame_index = run_outcome
        .first_frame_index()
        .map_or_else(|| "none".to_owned(), |frame_index| frame_index.to_string());
    let last_frame_index = run_outcome
        .last_frame_index()
        .map_or_else(|| "none".to_owned(), |frame_index| frame_index.to_string());

    let _ = write!(
        html_document,
        "<section class=\"viewer-summary\"><article class=\"summary-card\"><strong>{}</strong><span>Session id</span></article><article class=\"summary-card\"><strong>{}</strong><span>Attached consoles</span></article><article class=\"summary-card\"><strong>{}</strong><span>Published frames</span></article><article class=\"summary-card\"><strong>{}</strong><span>Session steps</span></article><article class=\"summary-card\"><strong>{}</strong><span>First frame</span></article><article class=\"summary-card\"><strong>{}</strong><span>Last frame</span></article></section>\n",
        run_outcome.session_id().0,
        run_outcome.attached_console_count(),
        run_outcome.completed_frame_publication_count(),
        run_outcome.session_step_count(),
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
            "<article class=\"console-card\"><div class=\"console-card__header\"><div><h2 class=\"console-card__title\">Console {}</h2><div class=\"console-card__status\">{}</div></div><div class=\"console-card__badge\">{}</div></div><canvas class=\"console-card__frame\" id=\"console-canvas-{}\" width=\"{}\" height=\"{}\"></canvas><div class=\"console-card__meta\"><div class=\"console-card__meta-block\"><span class=\"console-card__meta-label\">Boot</span><span class=\"console-card__meta-value\">{}</span></div><div class=\"console-card__meta-block\"><span class=\"console-card__meta-label\">Media</span><span class=\"console-card__meta-value\">{}</span></div><div class=\"console-card__meta-block\"><span class=\"console-card__meta-label\">Source</span><span class=\"console-card__meta-value\">{}</span></div><div class=\"console-card__meta-block\"><span class=\"console-card__meta-label\">Captured Scanlines</span><span class=\"console-card__meta-value\">{}</span></div></div></article>\n",
            console_card.console_index,
            escape_html_text(&publication_status),
            escape_html_text(&frame_badge),
            console_card.console_index,
            GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT,
            GBA_VISIBLE_SCANLINE_COUNT,
            escape_html_text(&console_card.boot_label),
            escape_html_text(&console_card.media_label),
            escape_html_text(&console_card.source_label),
            console_card.captured_scanline_count,
        );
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

fn build_console_cards(run_outcome: &HeadlessGbaLinkedSessionRunOutcome) -> Vec<HeadlessGbaLinkedSessionHtmlViewerConsoleCard> {
    let mut latest_publications_by_console_index: Vec<Option<&GbaLinkedSessionCompletedFramePublication>> = vec![None; run_outcome.attached_console_count()];
    for completed_frame_publication in run_outcome.completed_frame_publications() {
        let console_index = completed_frame_publication.console_index();
        if console_index < latest_publications_by_console_index.len() {
            latest_publications_by_console_index[console_index] = Some(completed_frame_publication);
        }
    }

    let final_machine_media_views = run_outcome.final_machine_media_views();

    (0..run_outcome.attached_console_count())
        .map(|console_index| {
            let latest_publication = latest_publications_by_console_index[console_index];
            let final_machine_media_view = final_machine_media_views.get(console_index).copied();

            let (boot_label, media_label, source_label) = final_machine_media_view
                .map(build_media_labels)
                .unwrap_or_else(|| ("None".to_owned(), "No final media snapshot.".to_owned(), "none".to_owned()));

            HeadlessGbaLinkedSessionHtmlViewerConsoleCard {
                console_index,
                frame_index: latest_publication.map(|completed_frame_publication| completed_frame_publication.completed_frame().frame_index().0),
                captured_scanline_count: latest_publication.map_or(0, |completed_frame_publication| {
                    completed_frame_publication
                        .completed_frame()
                        .visible_frame()
                        .captured_scanline_count()
                }),
                rgba_bytes: latest_publication.map_or_else(build_blank_rgba_frame, |completed_frame_publication| {
                    visible_frame_to_rgba_bytes(completed_frame_publication.completed_frame().visible_frame())
                }),
                boot_label,
                media_label,
                source_label,
            }
        })
        .collect()
}

fn build_media_labels(
    final_machine_media_view: crate::headless_gba_linked_session_machine_media_snapshot::HeadlessGbaLinkedSessionFinalMachineMediaView<'_>
) -> (String, String, String) {
    let Some(machine_load_report) = final_machine_media_view.machine_load_report() else {
        return (
            "None".to_owned(),
            "No cartridge or firmware loaded.".to_owned(),
            final_machine_media_view
                .cartridge_rom_source_path()
                .unwrap_or("none")
                .to_owned(),
        );
    };

    (
        format_boot_path(machine_load_report.boot_path()),
        format_media_label(machine_load_report),
        final_machine_media_view
            .cartridge_rom_source_path()
            .unwrap_or("none")
            .to_owned(),
    )
}

fn format_boot_path(boot_path: GbaMachineBootPath) -> String {
    match boot_path {
        GbaMachineBootPath::Bios => "BIOS".to_owned(),
        GbaMachineBootPath::SkipBios => "Skip BIOS".to_owned(),
        GbaMachineBootPath::Multiboot => "Multiboot".to_owned(),
    }
}

fn format_media_label(machine_load_report: &GbaProgramLoadReport) -> String {
    if let Some(cartridge_metadata) = machine_load_report.cartridge_metadata() {
        return format_cartridge_label(cartridge_metadata);
    }

    if let Some(firmware_metadata) = machine_load_report.firmware_metadata() {
        return format!(
            "Firmware {:?} checksum 0x{:08X}",
            firmware_metadata.image_kind(),
            firmware_metadata.bios_checksum()
        );
    }

    "No cartridge".to_owned()
}

fn format_cartridge_label(cartridge_metadata: &GbaCartridgeLoadMetadata) -> String {
    let header = cartridge_metadata.header();
    let game_title = header.game_title_text();
    let game_code = header.game_code_text();

    if game_title.is_empty() {
        return format!(
            "Cartridge {} ({} bytes visible)",
            if game_code.is_empty() { "unknown".to_owned() } else { game_code },
            cartridge_metadata.visible_rom_byte_count()
        );
    }

    format!(
        "{} ({}, {} bytes visible)",
        game_title,
        if game_code.is_empty() { "no code".to_owned() } else { game_code },
        cartridge_metadata.visible_rom_byte_count()
    )
}

fn build_blank_rgba_frame() -> Vec<u8> {
    let mut rgba_bytes = vec![0u8; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT * GBA_VISIBLE_SCANLINE_COUNT * 4];

    for alpha_index in (3..rgba_bytes.len()).step_by(4) {
        rgba_bytes[alpha_index] = 0xFF;
    }

    rgba_bytes
}

fn visible_frame_to_rgba_bytes(visible_frame: &GbaMachineVisibleFrame) -> Vec<u8> {
    let mut rgba_bytes = build_blank_rgba_frame();

    for scanline in 0..GBA_VISIBLE_SCANLINE_COUNT as u16 {
        let Some(scanline_colors) = visible_frame.scanline_colors(scanline) else {
            continue;
        };

        for (pixel_index, color) in scanline_colors.iter().enumerate() {
            let rgba_start_index = ((scanline as usize * GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT) + pixel_index) * 4;
            rgba_bytes[rgba_start_index] = gba_color_component_to_u8(color.red());
            rgba_bytes[rgba_start_index + 1] = gba_color_component_to_u8(color.green());
            rgba_bytes[rgba_start_index + 2] = gba_color_component_to_u8(color.blue());
        }
    }

    rgba_bytes
}

fn gba_color_component_to_u8(color_component: u8) -> u8 {
    (color_component << 3) | (color_component >> 2)
}

fn escape_html_text(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

struct HeadlessGbaLinkedSessionHtmlViewerConsoleCard {
    console_index: usize,
    frame_index: Option<u64>,
    captured_scanline_count: u16,
    rgba_bytes: Vec<u8>,
    boot_label: String,
    media_label: String,
    source_label: String,
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::write_gba_linked_session_html_viewer;
    use crate::headless_gba_linked_session_runner::{HeadlessGbaLinkedSessionRunConfiguration, run_gba_linked_session_on_emulation_thread};

    #[test]
    fn html_viewer_writer_renders_multiple_console_canvases_from_published_frames() {
        let run_outcome = run_gba_linked_session_on_emulation_thread(HeadlessGbaLinkedSessionRunConfiguration::default().with_machine_count(2)).unwrap();
        let output_file_path = create_temporary_output_file_path("multi-console-viewer");

        write_gba_linked_session_html_viewer(&output_file_path, &run_outcome).unwrap();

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

        write_gba_linked_session_html_viewer(&output_file_path, &run_outcome).unwrap();

        let html_document = fs::read_to_string(&output_file_path).unwrap();
        assert!(html_document.contains("data-console-count=\"3\""));
        assert!(html_document.contains("No completed frame published yet for this console."));
        assert!(html_document.contains("console-canvas-2"));

        fs::remove_file(output_file_path).unwrap();
    }

    fn create_temporary_output_file_path(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        std::env::temp_dir().join(format!("dolrus-app-headless-{test_name}-{}-{unique_suffix}.html", std::process::id()))
    }
}
