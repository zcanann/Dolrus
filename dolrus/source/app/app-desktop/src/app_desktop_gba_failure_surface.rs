use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use common_errors::DolrusError;

use crate::app_desktop_gba_cli_command::{build_app_desktop_cargo_command_line, build_repo_gba_multi_open_command_line, build_repo_gba_open_command_line};
use crate::app_desktop_headless_bridge::build_gba_headless_bridge_command_line;
use crate::app_desktop_html_surface_support::{discover_repository_root, escape_html_text};
use crate::{AppDesktopGbaBrowseCatalog, AppDesktopGbaLaunchPlan};

const CAPTURES_DIRECTORY_NAME: &str = "captures";
const DEFAULT_FAILURE_SURFACE_FILE_NAME: &str = "app-desktop-gba-failure.html";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppDesktopGbaFailureSurfaceSpec {
    failure_phase: String,
    failure_message: String,
    requested_arguments: Vec<String>,
    requested_command_line: String,
    attempted_rom_file_paths: Vec<PathBuf>,
    attempted_launch_plan: Option<AppDesktopGbaLaunchPlan>,
    browse_catalog: Option<AppDesktopGbaBrowseCatalog>,
}

impl AppDesktopGbaFailureSurfaceSpec {
    pub fn new(
        arguments: &[String],
        failure_phase: impl Into<String>,
        failure_message: impl Into<String>,
        attempted_rom_file_paths: Vec<PathBuf>,
        attempted_launch_plan: Option<AppDesktopGbaLaunchPlan>,
        browse_catalog: Option<AppDesktopGbaBrowseCatalog>,
    ) -> Self {
        let requested_command_line = if arguments.is_empty() {
            "app-desktop".to_owned()
        } else {
            format!("app-desktop {}", arguments.join(" "))
        };

        Self {
            failure_phase: failure_phase.into(),
            failure_message: failure_message.into(),
            requested_arguments: arguments.to_vec(),
            requested_command_line,
            attempted_rom_file_paths,
            attempted_launch_plan,
            browse_catalog,
        }
    }

    pub fn failure_phase(&self) -> &str {
        &self.failure_phase
    }

    pub fn failure_message(&self) -> &str {
        &self.failure_message
    }

    pub fn requested_command_line(&self) -> &str {
        &self.requested_command_line
    }

    pub fn requested_cargo_command_line(&self) -> String {
        build_app_desktop_cargo_command_line(&self.requested_arguments)
    }

    pub fn attempted_rom_file_paths(&self) -> &[PathBuf] {
        &self.attempted_rom_file_paths
    }

    pub fn attempted_launch_plan(&self) -> Option<&AppDesktopGbaLaunchPlan> {
        self.attempted_launch_plan.as_ref()
    }

    pub fn browse_catalog(&self) -> Option<&AppDesktopGbaBrowseCatalog> {
        self.browse_catalog.as_ref()
    }

    pub fn attempted_headless_command_line(&self) -> Option<String> {
        self.attempted_launch_plan
            .as_ref()
            .map(build_gba_headless_bridge_command_line)
    }
}

pub fn write_gba_failure_surface(
    working_directory: &Path,
    failure_surface_spec: &AppDesktopGbaFailureSurfaceSpec,
) -> Result<PathBuf, DolrusError> {
    let output_file_path = resolve_default_failure_surface_output_file_path(working_directory);
    let output_directory = output_file_path.parent().ok_or_else(|| {
        DolrusError::new(format!(
            "app-desktop could not create the GBA failure surface output path '{}' because it has no parent directory",
            output_file_path.display()
        ))
    })?;

    fs::create_dir_all(output_directory).map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not create the GBA failure surface output directory '{}': {error}",
            output_directory.display()
        ))
    })?;

    fs::write(&output_file_path, build_gba_failure_surface_document(failure_surface_spec)).map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not write the GBA failure surface output file '{}': {error}",
            output_file_path.display()
        ))
    })?;

    Ok(output_file_path)
}

fn resolve_default_failure_surface_output_file_path(working_directory: &Path) -> PathBuf {
    discover_repository_root(working_directory)
        .map(|repository_root| {
            repository_root
                .join(CAPTURES_DIRECTORY_NAME)
                .join(DEFAULT_FAILURE_SURFACE_FILE_NAME)
        })
        .unwrap_or_else(|| working_directory.join(DEFAULT_FAILURE_SURFACE_FILE_NAME))
}

fn build_gba_failure_surface_document(failure_surface_spec: &AppDesktopGbaFailureSurfaceSpec) -> String {
    let attempted_console_count = failure_surface_spec
        .attempted_launch_plan()
        .map(|launch_plan| launch_plan.console_launch_plans().len())
        .unwrap_or_else(|| failure_surface_spec.attempted_rom_file_paths().len());
    let repo_catalog_count = failure_surface_spec
        .browse_catalog()
        .map_or(0, |browse_catalog| browse_catalog.rom_entries().len());

    let mut html_document = String::new();
    html_document.push_str(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>Dolrus GBA Failure Surface</title>\n<style>\n:root {\n  color-scheme: light;\n  --page-background: #fbf1e8;\n  --panel-background: rgba(255, 250, 245, 0.97);\n  --panel-border: #d8c3b4;\n  --panel-shadow: rgba(61, 31, 18, 0.18);\n  --ink-strong: #2f190f;\n  --ink-soft: #76584c;\n  --danger: #8b2e1f;\n  --danger-soft: #f6d8d1;\n  --warning: #916316;\n  --warning-soft: #f7e8bf;\n}\n* {\n  box-sizing: border-box;\n}\nbody {\n  margin: 0;\n  min-height: 100vh;\n  font-family: Georgia, \"Palatino Linotype\", serif;\n  color: var(--ink-strong);\n  background:\n    radial-gradient(circle at top left, rgba(187, 104, 74, 0.22), transparent 30%),\n    radial-gradient(circle at right, rgba(223, 193, 138, 0.35), transparent 24%),\n    linear-gradient(180deg, #fff8f1 0%, var(--page-background) 100%);\n}\nmain {\n  width: min(1500px, calc(100vw - 32px));\n  margin: 0 auto;\n  padding: 32px 0 48px;\n}\nheader {\n  margin-bottom: 24px;\n}\nh1 {\n  margin: 0;\n  font-size: clamp(2rem, 3vw, 3.4rem);\n  line-height: 1;\n}\nheader p {\n  margin: 10px 0 0;\n  max-width: 82ch;\n  color: var(--ink-soft);\n  font-size: 1rem;\n}\n.summary-grid,\n.details-grid,\n.catalog-grid {\n  display: grid;\n  gap: 14px;\n}\n.summary-grid {\n  grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));\n  margin: 24px 0;\n}\n.details-grid,\n.catalog-grid {\n  grid-template-columns: repeat(auto-fit, minmax(320px, 1fr));\n}\n.summary-card,\n.panel-card,\n.catalog-card {\n  background: var(--panel-background);\n  border: 1px solid var(--panel-border);\n  border-radius: 18px;\n  box-shadow: 0 18px 42px -28px var(--panel-shadow);\n}\n.summary-card {\n  padding: 16px 18px;\n}\n.summary-card strong {\n  display: block;\n  font-size: 1.55rem;\n}\n.summary-card span {\n  color: var(--ink-soft);\n  font-size: 0.95rem;\n}\n.panel-card,\n.catalog-card {\n  padding: 18px 20px;\n}\n.panel-card h2,\n.catalog-card h2 {\n  margin: 0 0 12px;\n  font-size: 1.15rem;\n}\n.panel-card p,\n.panel-card li,\n.catalog-card p {\n  color: var(--ink-soft);\n}\n.panel-card ul {\n  margin: 0;\n  padding-left: 20px;\n}\n.failure-message {\n  margin: 0;\n  padding: 14px 16px;\n  border-radius: 14px;\n  color: var(--danger);\n  background: var(--danger-soft);\n  border: 1px solid rgba(139, 46, 31, 0.16);\n}\n.meta-block {\n  margin-top: 12px;\n  padding: 12px 14px;\n  border-radius: 14px;\n  background: rgba(255, 246, 235, 0.88);\n  border: 1px solid rgba(145, 99, 22, 0.12);\n}\n.command-block {\n  margin-top: 12px;\n  padding: 14px 16px;\n  border-radius: 14px;\n  background: rgba(47, 25, 15, 0.92);\n  overflow-x: auto;\n}\n.command-block code {\n  color: #fff7ef;\n}\n.meta-label {\n  display: block;\n  margin-bottom: 4px;\n  color: var(--ink-soft);\n  font-size: 0.78rem;\n  text-transform: uppercase;\n  letter-spacing: 0.06em;\n}\n.meta-value {\n  display: block;\n  font-size: 0.95rem;\n  word-break: break-word;\n}\n.catalog-card__badge {\n  display: inline-block;\n  margin-bottom: 10px;\n  padding: 6px 10px;\n  border-radius: 999px;\n  font-size: 0.82rem;\n  font-weight: 700;\n  letter-spacing: 0.04em;\n  text-transform: uppercase;\n}\n.catalog-card__badge--present {\n  color: #2f6b41;\n  background: #dbeedc;\n}\n.catalog-card__badge--missing {\n  color: var(--warning);\n  background: var(--warning-soft);\n}\n.empty-state {\n  margin: 0;\n}\ncode {\n  font-family: \"Cascadia Code\", \"SFMono-Regular\", Consolas, monospace;\n  font-size: 0.92em;\n}\n@media (max-width: 640px) {\n  main {\n    width: min(100vw - 20px, 1500px);\n    padding-top: 20px;\n  }\n\n  .details-grid,\n  .catalog-grid {\n    grid-template-columns: 1fr;\n  }\n}\n</style>\n</head>\n<body>\n<main>\n<header>\n<h1>Dolrus GBA Failure Surface</h1>\n<p>The desktop GBA browse/open path hit a recoverable owner-facing failure. This page captures the attempted launch context so the next action stays visible even when the terminal output is hidden.</p>\n</header>\n",
    );

    let _ = write!(
        html_document,
        "<section class=\"summary-grid\"><article class=\"summary-card\"><strong>{}</strong><span>Failure phase</span></article><article class=\"summary-card\"><strong>{}</strong><span>Attempted consoles</span></article><article class=\"summary-card\"><strong>{}</strong><span>Repo GBA ROMs</span></article></section>\n",
        escape_html_text(failure_surface_spec.failure_phase()),
        attempted_console_count,
        repo_catalog_count,
    );

    let _ = write!(
        html_document,
        "<section class=\"details-grid\"><article class=\"panel-card\"><h2>Failure</h2><p class=\"failure-message\">{}</p><div class=\"meta-block\"><span class=\"meta-label\">Requested command</span><span class=\"meta-value\"><code>{}</code></span></div>{}{}</article><article class=\"panel-card\"><h2>Next Steps</h2><p>Run the desktop retry command from <code>dolrus</code> to repeat the owner-facing flow, or use the headless bridge command below when you want to bypass the desktop browser handoff while debugging.</p>{}<ul><li>Fix the failure above, then rerun <code>app-desktop</code> or the requested command.</li><li>Use <code>app-desktop --open-game-library-gba-rom QUERY</code> to bypass the picker with a scripted repo launch.</li><li>Use <code>app-desktop --open-gba-rom-file PATH</code> when the ROM lives outside <code>game_library/gba</code>.</li></ul></article></section>\n",
        escape_html_text(failure_surface_spec.failure_message()),
        escape_html_text(failure_surface_spec.requested_command_line()),
        format_requested_desktop_command_block(failure_surface_spec),
        format_attempted_headless_launch_command_block(failure_surface_spec),
        format_next_step_command_blocks(failure_surface_spec),
    );

    html_document.push_str(&format_attempted_launch_details(failure_surface_spec));
    html_document.push_str(&format_repo_catalog_cards(failure_surface_spec));
    html_document.push_str("</main>\n</body>\n</html>\n");
    html_document
}

fn format_requested_desktop_command_block(failure_surface_spec: &AppDesktopGbaFailureSurfaceSpec) -> String {
    format!(
        "<div class=\"command-block\"><span class=\"meta-label\">Cargo retry</span><code>{}</code></div>",
        escape_html_text(&failure_surface_spec.requested_cargo_command_line())
    )
}

fn format_attempted_headless_launch_command_block(failure_surface_spec: &AppDesktopGbaFailureSurfaceSpec) -> String {
    let Some(attempted_headless_command_line) = failure_surface_spec.attempted_headless_command_line() else {
        return String::new();
    };

    format!(
        "<div class=\"command-block\"><span class=\"meta-label\">Headless launch</span><code>{}</code></div>",
        escape_html_text(&attempted_headless_command_line)
    )
}

fn format_next_step_command_blocks(failure_surface_spec: &AppDesktopGbaFailureSurfaceSpec) -> String {
    let Some(browse_catalog) = failure_surface_spec.browse_catalog() else {
        return String::new();
    };
    let Some(first_browse_entry) = browse_catalog.rom_entries().first() else {
        return String::new();
    };

    let mut command_blocks = String::new();
    let _ = write!(
        command_blocks,
        "<div class=\"command-block\"><span class=\"meta-label\">Exact repo launch</span><code>{}</code></div>",
        escape_html_text(&build_repo_gba_open_command_line(first_browse_entry.cartridge_rom_file_name()))
    );

    if browse_catalog.rom_entries().len() >= 2 {
        let exact_rom_queries = browse_catalog
            .rom_entries()
            .iter()
            .take(2)
            .map(|browse_entry| browse_entry.cartridge_rom_file_name())
            .collect::<Vec<_>>();
        let _ = write!(
            command_blocks,
            "<div class=\"command-block\"><span class=\"meta-label\">Two-console repo launch</span><code>{}</code></div>",
            escape_html_text(&build_repo_gba_multi_open_command_line(&exact_rom_queries))
        );
    }

    command_blocks
}

fn format_attempted_launch_details(failure_surface_spec: &AppDesktopGbaFailureSurfaceSpec) -> String {
    if let Some(launch_plan) = failure_surface_spec.attempted_launch_plan() {
        let mut section = String::new();
        section.push_str("<section class=\"details-grid\">\n");

        for console_launch_plan in launch_plan.console_launch_plans() {
            let _ = write!(
                section,
                "<article class=\"panel-card\"><h2>Attempted Console {}</h2><div class=\"meta-block\"><span class=\"meta-label\">ROM path</span><span class=\"meta-value\">{}</span></div><div class=\"meta-block\"><span class=\"meta-label\">Save output</span><span class=\"meta-value\">{}</span></div><div class=\"meta-block\"><span class=\"meta-label\">HTML viewer output</span><span class=\"meta-value\">{}</span></div></article>\n",
                console_launch_plan.console_index(),
                escape_html_text(
                    &console_launch_plan
                        .cartridge_rom_file_path()
                        .display()
                        .to_string()
                ),
                escape_html_text(
                    &console_launch_plan
                        .cartridge_save_output_file_path()
                        .display()
                        .to_string()
                ),
                escape_html_text(&launch_plan.html_viewer_output_file_path().display().to_string()),
            );
        }

        section.push_str("</section>\n");
        return section;
    }

    if failure_surface_spec.attempted_rom_file_paths().is_empty() {
        return String::new();
    }

    let mut section = String::new();
    section.push_str("<section class=\"details-grid\">\n");
    for (attempted_rom_index, attempted_rom_file_path) in failure_surface_spec
        .attempted_rom_file_paths()
        .iter()
        .enumerate()
    {
        let _ = write!(
            section,
            "<article class=\"panel-card\"><h2>Attempted ROM {}</h2><div class=\"meta-block\"><span class=\"meta-label\">ROM path</span><span class=\"meta-value\">{}</span></div></article>\n",
            attempted_rom_index,
            escape_html_text(&attempted_rom_file_path.display().to_string()),
        );
    }
    section.push_str("</section>\n");
    section
}

fn format_repo_catalog_cards(failure_surface_spec: &AppDesktopGbaFailureSurfaceSpec) -> String {
    let Some(browse_catalog) = failure_surface_spec.browse_catalog() else {
        return String::new();
    };

    if browse_catalog.rom_entries().is_empty() {
        return "<section class=\"panel-card\"><h2>Repo Game Library</h2><p class=\"empty-state\">No repo GBA ROMs are currently available in <code>game_library/gba</code>.</p></section>\n".to_owned();
    }

    let mut section = String::new();
    section.push_str("<section class=\"catalog-grid\">\n");
    for browse_entry in browse_catalog.rom_entries() {
        let save_badge_class = if browse_entry.cartridge_save_file_exists() {
            "catalog-card__badge catalog-card__badge--present"
        } else {
            "catalog-card__badge catalog-card__badge--missing"
        };
        let save_badge_label = if browse_entry.cartridge_save_file_exists() {
            "Save present"
        } else {
            "Save missing"
        };
        let _ = write!(
            section,
            "<article class=\"catalog-card\"><div class=\"{}\">{}</div><h2>{}</h2><div class=\"meta-block\"><span class=\"meta-label\">ROM path</span><span class=\"meta-value\">{}</span></div><div class=\"meta-block\"><span class=\"meta-label\">Save path</span><span class=\"meta-value\">{}</span></div><div class=\"command-block\"><span class=\"meta-label\">Desktop repo launch</span><code>{}</code></div></article>\n",
            save_badge_class,
            save_badge_label,
            escape_html_text(browse_entry.cartridge_rom_file_name()),
            escape_html_text(&browse_entry.cartridge_rom_file_path().display().to_string()),
            escape_html_text(&browse_entry.cartridge_save_file_path().display().to_string()),
            escape_html_text(&build_repo_gba_open_command_line(browse_entry.cartridge_rom_file_name())),
        );
    }
    section.push_str("</section>\n");
    section
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{AppDesktopGbaFailureSurfaceSpec, write_gba_failure_surface};
    use crate::{AppDesktopGbaBrowseCatalog, AppDesktopGbaBrowseEntry, AppDesktopGbaConsoleLaunchPlan, AppDesktopGbaLaunchPlan};

    #[test]
    fn write_gba_failure_surface_writes_attempted_launch_details_to_the_default_capture_path() {
        let temporary_repository_root = create_temporary_repository_layout("failure-surface");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let failure_surface_spec = AppDesktopGbaFailureSurfaceSpec::new(
            &["--open-gba-rom-file".to_owned(), "Golden Sun.gba".to_owned()],
            "launch execution",
            "app-desktop GBA headless bridge command failed",
            vec![
                temporary_repository_root
                    .join("game_library")
                    .join("gba")
                    .join("Golden Sun.gba"),
            ],
            Some(AppDesktopGbaLaunchPlan {
                console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                    console_index: 0,
                    bios_file_path: temporary_repository_root
                        .join("game_library")
                        .join("gba_bios.bin"),
                    cartridge_rom_file_path: temporary_repository_root
                        .join("game_library")
                        .join("gba")
                        .join("Golden Sun.gba"),
                    cartridge_save_output_file_path: temporary_repository_root
                        .join("game_library")
                        .join("gba")
                        .join("Golden Sun.sav"),
                }],
                html_viewer_output_file_path: temporary_repository_root
                    .join("captures")
                    .join("app-desktop-gba-session.html"),
            }),
            Some(AppDesktopGbaBrowseCatalog {
                rom_entries: vec![AppDesktopGbaBrowseEntry {
                    cartridge_rom_file_name: "Golden Sun.gba".to_owned(),
                    cartridge_rom_file_path: temporary_repository_root
                        .join("game_library")
                        .join("gba")
                        .join("Golden Sun.gba"),
                    cartridge_save_file_path: temporary_repository_root
                        .join("game_library")
                        .join("gba")
                        .join("Golden Sun.sav"),
                    cartridge_save_file_exists: false,
                }],
            }),
        );

        let output_file_path = write_gba_failure_surface(&nested_working_directory, &failure_surface_spec).unwrap();

        assert_eq!(
            output_file_path,
            temporary_repository_root
                .join("captures")
                .join("app-desktop-gba-failure.html")
        );

        let html_document = fs::read_to_string(&output_file_path).unwrap();
        assert!(html_document.contains("Dolrus GBA Failure Surface"));
        assert!(html_document.contains("Requested command"));
        assert!(html_document.contains("Cargo retry"));
        assert!(html_document.contains("Headless launch"));
        assert!(html_document.contains("Attempted Console 0"));
        assert!(html_document.contains("Desktop repo launch"));
        assert!(html_document.contains("cargo run -q -p app-desktop -- --open-gba-rom-file &quot;Golden Sun.gba&quot;"));
        assert!(html_document.contains("cargo run -q -p app-desktop -- --open-game-library-gba-rom &quot;Golden Sun.gba&quot;"));
        assert!(html_document.contains("Golden Sun.gba"));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn write_gba_failure_surface_reports_empty_repo_catalog_guidance() {
        let temporary_repository_root = create_temporary_repository_layout("failure-surface-empty-catalog");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let failure_surface_spec = AppDesktopGbaFailureSurfaceSpec::new(
            &[],
            "browse surface open",
            "platform-browser-launch could not open the HTML viewer file",
            Vec::new(),
            None,
            Some(AppDesktopGbaBrowseCatalog { rom_entries: Vec::new() }),
        );

        let output_file_path = write_gba_failure_surface(&nested_working_directory, &failure_surface_spec).unwrap();

        let html_document = fs::read_to_string(&output_file_path).unwrap();
        assert!(html_document.contains("No repo GBA ROMs are currently available"));
        assert!(html_document.contains("app-desktop --open-gba-rom-file PATH"));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root = std::env::temp_dir().join(format!("dolrus-app-desktop-{test_name}-{}-{unique_suffix}", std::process::id()));

        if temporary_repository_root.exists() {
            fs::remove_dir_all(&temporary_repository_root).unwrap();
        }

        fs::create_dir_all(temporary_repository_root.join("game_library").join("gba")).unwrap();
        fs::create_dir_all(temporary_repository_root.join("dolrus").join("source")).unwrap();
        fs::write(temporary_repository_root.join("AGENTS.md"), "# test").unwrap();
        fs::write(
            temporary_repository_root
                .join("game_library")
                .join("gba_bios.bin"),
            [0u8; 16],
        )
        .unwrap();

        temporary_repository_root
    }
}
