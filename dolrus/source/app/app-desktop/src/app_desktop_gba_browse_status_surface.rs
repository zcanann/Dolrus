use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use common_errors::DolrusError;

use crate::AppDesktopGbaBrowseCatalog;
use crate::app_desktop_gba_cli_command::{build_repo_gba_multi_open_command_line, build_repo_gba_open_command_line};
use crate::app_desktop_html_surface_support::{discover_repository_root, escape_html_text};

const DEFAULT_BROWSE_STATUS_SURFACE_FILE_NAME: &str = "app-desktop-gba-browse.html";
const CAPTURES_DIRECTORY_NAME: &str = "captures";

pub fn write_gba_browse_status_surface(
    working_directory: &Path,
    browse_catalog: &AppDesktopGbaBrowseCatalog,
) -> Result<PathBuf, DolrusError> {
    let output_file_path = resolve_default_browse_status_surface_output_file_path(working_directory);
    let output_directory = output_file_path.parent().ok_or_else(|| {
        DolrusError::new(format!(
            "app-desktop could not create the GBA browse status surface output path '{}' because it has no parent directory",
            output_file_path.display()
        ))
    })?;

    fs::create_dir_all(output_directory).map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not create the GBA browse status surface output directory '{}': {error}",
            output_directory.display()
        ))
    })?;

    fs::write(&output_file_path, build_gba_browse_status_surface_document(browse_catalog)).map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not write the GBA browse status surface output file '{}': {error}",
            output_file_path.display()
        ))
    })?;

    Ok(output_file_path)
}

fn resolve_default_browse_status_surface_output_file_path(working_directory: &Path) -> PathBuf {
    discover_repository_root(working_directory)
        .map(|repository_root| {
            repository_root
                .join(CAPTURES_DIRECTORY_NAME)
                .join(DEFAULT_BROWSE_STATUS_SURFACE_FILE_NAME)
        })
        .unwrap_or_else(|| working_directory.join(DEFAULT_BROWSE_STATUS_SURFACE_FILE_NAME))
}

fn build_gba_browse_status_surface_document(browse_catalog: &AppDesktopGbaBrowseCatalog) -> String {
    let present_save_count = browse_catalog
        .rom_entries()
        .iter()
        .filter(|browse_entry| browse_entry.cartridge_save_file_exists())
        .count();
    let missing_save_count = browse_catalog
        .rom_entries()
        .len()
        .saturating_sub(present_save_count);
    let mut html_document = String::new();
    html_document.push_str(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>Dolrus GBA Browse Surface</title>\n<style>\n:root {\n  color-scheme: light;\n  --page-background: #f7f0e4;\n  --panel-background: rgba(255, 250, 242, 0.96);\n  --panel-border: #d7c5aa;\n  --panel-shadow: rgba(54, 36, 17, 0.14);\n  --ink-strong: #24170c;\n  --ink-soft: #705b46;\n  --accent: #9f4f30;\n  --accent-soft: #f1d5bf;\n  --success: #2f6b41;\n  --success-soft: #dbeedc;\n  --warning: #8a5b14;\n  --warning-soft: #f8e7b8;\n}\n* {\n  box-sizing: border-box;\n}\nbody {\n  margin: 0;\n  min-height: 100vh;\n  font-family: Georgia, \"Palatino Linotype\", serif;\n  color: var(--ink-strong);\n  background:\n    radial-gradient(circle at top left, rgba(221, 181, 140, 0.5), transparent 32%),\n    radial-gradient(circle at top right, rgba(159, 79, 48, 0.18), transparent 24%),\n    linear-gradient(180deg, #fcf6ea 0%, var(--page-background) 100%);\n}\nmain {\n  width: min(1500px, calc(100vw - 32px));\n  margin: 32px auto 48px;\n}\nheader {\n  margin-bottom: 24px;\n}\nh1 {\n  margin: 0;\n  font-size: clamp(2rem, 3vw, 3.4rem);\n  line-height: 1;\n}\nheader p {\n  margin: 10px 0 0;\n  max-width: 76ch;\n  color: var(--ink-soft);\n  font-size: 1rem;\n}\n.summary-grid,\n.rom-grid {\n  display: grid;\n  gap: 14px;\n}\n.summary-grid {\n  grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));\n  margin: 24px 0;\n}\n.summary-card,\n.rom-card,\n.guidance-card {\n  background: var(--panel-background);\n  border: 1px solid var(--panel-border);\n  border-radius: 18px;\n  box-shadow: 0 18px 42px -28px var(--panel-shadow);\n}\n.summary-card {\n  padding: 16px 18px;\n}\n.summary-card strong {\n  display: block;\n  font-size: 1.55rem;\n}\n.summary-card span {\n  color: var(--ink-soft);\n  font-size: 0.95rem;\n}\n.guidance-card {\n  margin-bottom: 20px;\n  padding: 18px 20px;\n}\n.guidance-card h2 {\n  margin: 0 0 10px;\n  font-size: 1.25rem;\n}\n.guidance-card p,\n.guidance-card li {\n  color: var(--ink-soft);\n}\n.guidance-card ul {\n  margin: 0;\n  padding-left: 20px;\n}\n.rom-grid {\n  grid-template-columns: repeat(auto-fit, minmax(320px, 1fr));\n}\n.rom-card {\n  padding: 16px;\n}\n.rom-card__header {\n  display: flex;\n  align-items: start;\n  justify-content: space-between;\n  gap: 12px;\n  margin-bottom: 12px;\n}\n.rom-card__title {\n  margin: 0;\n  font-size: 1.15rem;\n  word-break: break-word;\n}\n.rom-card__badge {\n  white-space: nowrap;\n  padding: 6px 10px;\n  border-radius: 999px;\n  font-size: 0.82rem;\n  font-weight: 700;\n  letter-spacing: 0.04em;\n  text-transform: uppercase;\n}\n.rom-card__badge--present {\n  color: var(--success);\n  background: var(--success-soft);\n}\n.rom-card__badge--missing {\n  color: var(--warning);\n  background: var(--warning-soft);\n}\n.rom-card__meta {\n  display: grid;\n  gap: 10px;\n}\n.rom-card__meta-block {\n  padding: 10px 12px;\n  border-radius: 12px;\n  background: rgba(255, 246, 232, 0.88);\n  border: 1px solid rgba(159, 79, 48, 0.12);\n}\n.command-block {\n  padding: 14px 16px;\n  border-radius: 14px;\n  background: rgba(36, 23, 12, 0.94);\n  overflow-x: auto;\n}\n.command-block code {\n  color: #fff9f0;\n}\n.rom-card__meta-label {\n  display: block;\n  margin-bottom: 4px;\n  color: var(--ink-soft);\n  font-size: 0.78rem;\n  text-transform: uppercase;\n  letter-spacing: 0.06em;\n}\n.rom-card__meta-value {\n  font-size: 0.95rem;\n  word-break: break-word;\n}\n.empty-state {\n  margin: 0;\n  color: var(--ink-soft);\n}\ncode {\n  font-family: \"Cascadia Code\", \"SFMono-Regular\", Consolas, monospace;\n  font-size: 0.92em;\n}\n@media (max-width: 640px) {\n  main {\n    width: min(100vw - 20px, 1500px);\n    margin-top: 20px;\n  }\n\n  .rom-grid {\n    grid-template-columns: 1fr;\n  }\n}\n</style>\n</head>\n<body>\n<main>\n<header>\n<h1>Dolrus GBA Browse Surface</h1>\n<p>No ROM launch was started because the native no-argument picker was canceled before the desktop bridge opened a session. This browser-backed surface keeps the repo game library visible without dropping the owner into a terminal-only dead end.</p>\n</header>\n",
    );

    let _ = write!(
        html_document,
        "<section class=\"summary-grid\"><article class=\"summary-card\"><strong>{}</strong><span>Repo GBA ROMs</span></article><article class=\"summary-card\"><strong>{}</strong><span>Saves present</span></article><article class=\"summary-card\"><strong>{}</strong><span>Saves missing</span></article></section>\n",
        browse_catalog.rom_entries().len(),
        present_save_count,
        missing_save_count,
    );

    html_document.push_str(
        "<section class=\"guidance-card\"><h2>Next Steps</h2><p>Run these commands from <code>dolrus</code> to turn the current repo catalog into an immediate desktop launch without going back through the no-argument picker first.</p><ul><li>Run <code>app-desktop</code> again to reopen the native GBA picker.</li><li>Use <code>app-desktop --open-game-library-gba-rom QUERY</code> for a scripted repo launch.</li><li>Use <code>app-desktop --open-gba-rom-file PATH</code> for a direct external ROM launch.</li></ul></section>\n",
    );

    if browse_catalog.rom_entries().is_empty() {
        html_document.push_str(
            "<section class=\"guidance-card\"><p class=\"empty-state\">No repo GBA ROMs are currently available in <code>game_library/gba</code>. The next no-argument launch can still use the native file picker for direct ROM files.</p></section>\n",
        );
    } else {
        let exact_rom_queries = browse_catalog
            .rom_entries()
            .iter()
            .take(2)
            .map(|browse_entry| browse_entry.cartridge_rom_file_name())
            .collect::<Vec<_>>();
        let _ = write!(
            html_document,
            "<section class=\"guidance-card\"><h2>Copy-Ready Commands</h2><div class=\"rom-card__meta\"><div class=\"command-block\"><span class=\"rom-card__meta-label\">Exact repo launch</span><code>{}</code></div>{}</div></section>\n",
            escape_html_text(&build_repo_gba_open_command_line(browse_catalog.rom_entries()[0].cartridge_rom_file_name())),
            format_two_console_command_block(&exact_rom_queries),
        );
        html_document.push_str("<section class=\"rom-grid\">\n");
        for browse_entry in browse_catalog.rom_entries() {
            let save_status_label = if browse_entry.cartridge_save_file_exists() {
                "Save present"
            } else {
                "Save missing"
            };
            let save_status_class = if browse_entry.cartridge_save_file_exists() {
                "rom-card__badge rom-card__badge--present"
            } else {
                "rom-card__badge rom-card__badge--missing"
            };
            let _ = write!(
                html_document,
                "<article class=\"rom-card\"><div class=\"rom-card__header\"><h2 class=\"rom-card__title\">{}</h2><div class=\"{}\">{}</div></div><div class=\"rom-card__meta\"><div class=\"rom-card__meta-block\"><span class=\"rom-card__meta-label\">ROM path</span><span class=\"rom-card__meta-value\">{}</span></div><div class=\"rom-card__meta-block\"><span class=\"rom-card__meta-label\">Save path</span><span class=\"rom-card__meta-value\">{}</span></div><div class=\"command-block\"><span class=\"rom-card__meta-label\">Desktop repo launch</span><code>{}</code></div></div></article>\n",
                escape_html_text(browse_entry.cartridge_rom_file_name()),
                save_status_class,
                save_status_label,
                escape_html_text(&browse_entry.cartridge_rom_file_path().display().to_string()),
                escape_html_text(&browse_entry.cartridge_save_file_path().display().to_string()),
                escape_html_text(&build_repo_gba_open_command_line(browse_entry.cartridge_rom_file_name())),
            );
        }
        html_document.push_str("</section>\n");
    }

    html_document.push_str("</main>\n</body>\n</html>\n");
    html_document
}

fn format_two_console_command_block(exact_rom_queries: &[&str]) -> String {
    if exact_rom_queries.len() < 2 {
        return String::new();
    }

    format!(
        "<div class=\"command-block\"><span class=\"rom-card__meta-label\">Two-console repo launch</span><code>{}</code></div>",
        escape_html_text(&build_repo_gba_multi_open_command_line(exact_rom_queries))
    )
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::write_gba_browse_status_surface;
    use crate::{AppDesktopGbaBrowseCatalog, AppDesktopGbaBrowseEntry};

    #[test]
    fn write_gba_browse_status_surface_writes_repo_catalog_cards_to_the_default_capture_path() {
        let temporary_repository_root = create_temporary_repository_layout("browse-status-surface");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let output_file_path = write_gba_browse_status_surface(
            &nested_working_directory,
            &AppDesktopGbaBrowseCatalog {
                rom_entries: vec![
                    AppDesktopGbaBrowseEntry {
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
                    },
                    AppDesktopGbaBrowseEntry {
                        cartridge_rom_file_name: "Mario & Luigi <USA>.gba".to_owned(),
                        cartridge_rom_file_path: temporary_repository_root
                            .join("game_library")
                            .join("gba")
                            .join("Mario & Luigi <USA>.gba"),
                        cartridge_save_file_path: temporary_repository_root
                            .join("game_library")
                            .join("gba")
                            .join("Mario & Luigi <USA>.sav"),
                        cartridge_save_file_exists: true,
                    },
                ],
            },
        )
        .unwrap();

        assert_eq!(
            output_file_path,
            temporary_repository_root
                .join("captures")
                .join("app-desktop-gba-browse.html")
        );

        let html_document = fs::read_to_string(&output_file_path).unwrap();
        assert!(html_document.contains("Dolrus GBA Browse Surface"));
        assert!(html_document.contains("Repo GBA ROMs"));
        assert!(html_document.contains("Save missing"));
        assert!(html_document.contains("Save present"));
        assert!(html_document.contains("Copy-Ready Commands"));
        assert!(html_document.contains("Desktop repo launch"));
        assert!(html_document.contains("cargo run -q -p app-desktop -- --open-game-library-gba-rom &quot;Golden Sun.gba&quot;"));
        assert!(
            html_document.contains(
                "cargo run -q -p app-desktop -- --open-game-library-gba-rom &quot;Golden Sun.gba&quot; --open-game-library-gba-rom &quot;Mario &amp; Luigi &lt;USA&gt;.gba&quot;"
            )
        );
        assert!(html_document.contains("Mario &amp; Luigi &lt;USA&gt;.gba"));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn write_gba_browse_status_surface_reports_empty_catalog_guidance() {
        let temporary_repository_root = create_temporary_repository_layout("browse-status-surface-empty");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let output_file_path = write_gba_browse_status_surface(&nested_working_directory, &AppDesktopGbaBrowseCatalog { rom_entries: Vec::new() }).unwrap();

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

        temporary_repository_root
    }
}
