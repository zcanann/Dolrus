use std::fmt::Write as _;
use std::path::Path;

use crate::app_desktop_headless_bridge::build_gba_headless_bridge_command_line;
use crate::{AppDesktopGbaBrowseCatalog, AppDesktopGbaLaunchPlan};

pub fn format_gba_browse_catalog(browse_catalog: &AppDesktopGbaBrowseCatalog) -> String {
    let mut formatted_output = String::new();
    let _ = write!(
        formatted_output,
        "Dolrus desktop GBA browse catalog.\nGBA ROMs: {}.",
        browse_catalog.rom_entries().len()
    );

    for (entry_index, browse_entry) in browse_catalog.rom_entries().iter().enumerate() {
        let save_status = if browse_entry.cartridge_save_file_exists() { "present" } else { "missing" };
        let _ = write!(
            formatted_output,
            "\ngba-rom-entry index={} file={} save={} rom-path={} save-path={}",
            entry_index,
            browse_entry.cartridge_rom_file_name(),
            save_status,
            browse_entry.cartridge_rom_file_path().display(),
            browse_entry.cartridge_save_file_path().display(),
        );
    }

    if !browse_catalog.rom_entries().is_empty() {
        formatted_output.push_str(
            "\nEnter one or more browse indexes at the no-argument prompt, type 'pick' for a native ROM file dialog, use file=PATH for direct ROM files, or use --open-game-library-gba-rom QUERY / --open-gba-rom-file PATH to turn selections into the current HTML-backed GBA launch plan.",
        );
    }

    formatted_output
}

pub fn format_gba_launch_execution(
    launch_plan: &AppDesktopGbaLaunchPlan,
    opened_html_viewer_file_path: &Path,
    headless_output: &str,
) -> String {
    let mut formatted_output = String::new();
    let _ = write!(
        formatted_output,
        "Dolrus desktop GBA launch completed.\nGBA consoles: {}.\nhtml-viewer-output path={}\nviewer-status opened-in-default-browser",
        launch_plan.console_launch_plans().len(),
        opened_html_viewer_file_path.display(),
    );

    for console_launch_plan in launch_plan.console_launch_plans() {
        let _ = write!(
            formatted_output,
            "\nlaunch-console console={} bios={} rom={} save-output={}",
            console_launch_plan.console_index(),
            console_launch_plan.bios_file_path().display(),
            console_launch_plan.cartridge_rom_file_path().display(),
            console_launch_plan.cartridge_save_output_file_path().display(),
        );
    }

    let _ = write!(formatted_output, "\nheadless-launch {}", build_gba_headless_bridge_command_line(launch_plan));

    if !headless_output.is_empty() {
        let _ = write!(formatted_output, "\nheadless-output\n{headless_output}");
    }

    formatted_output
}

pub fn format_gba_browse_status_surface_opened(
    browse_catalog: &AppDesktopGbaBrowseCatalog,
    opened_html_surface_file_path: &Path,
) -> String {
    let present_save_count = browse_catalog
        .rom_entries()
        .iter()
        .filter(|browse_entry| browse_entry.cartridge_save_file_exists())
        .count();

    format!(
        "Dolrus desktop GBA browse surface opened.\nGBA ROMs: {}.\nSaves present: {}.\nhtml-browse-surface path={}\nbrowse-surface-status opened-in-default-browser\nNo GBA launch requested.",
        browse_catalog.rom_entries().len(),
        present_save_count,
        opened_html_surface_file_path.display(),
    )
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use crate::{
        AppDesktopGbaBrowseCatalog, AppDesktopGbaBrowseEntry, AppDesktopGbaConsoleLaunchPlan, AppDesktopGbaLaunchPlan, format_gba_browse_catalog,
        format_gba_browse_status_surface_opened, format_gba_launch_execution,
    };

    #[test]
    fn format_gba_browse_catalog_reports_save_presence_for_each_entry() {
        let browse_catalog = AppDesktopGbaBrowseCatalog {
            rom_entries: vec![
                AppDesktopGbaBrowseEntry {
                    cartridge_rom_file_name: "Golden Sun.gba".to_owned(),
                    cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
                    cartridge_save_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"),
                    cartridge_save_file_exists: false,
                },
                AppDesktopGbaBrowseEntry {
                    cartridge_rom_file_name: "Metroid Fusion.gba".to_owned(),
                    cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"),
                    cartridge_save_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.sav"),
                    cartridge_save_file_exists: true,
                },
            ],
        };

        let formatted_output = format_gba_browse_catalog(&browse_catalog);

        assert!(formatted_output.contains("GBA ROMs: 2."));
        assert!(formatted_output.contains("\ngba-rom-entry index=0 file=Golden Sun.gba save=missing"));
        assert!(formatted_output.contains("\ngba-rom-entry index=1 file=Metroid Fusion.gba save=present"));
    }

    #[test]
    fn format_gba_launch_execution_reports_the_completed_headless_bridge_output() {
        let launch_plan = AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba_bios.bin"),
                cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
                cartridge_save_output_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"),
            }],
            html_viewer_output_file_path: PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"),
        };

        let formatted_output = format_gba_launch_execution(
            &launch_plan,
            Path::new("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"),
            "Published frames: 1.\nhtml-viewer-output path=C:/Projects/Dolrus/captures/app-desktop-gba-session.html",
        );

        assert!(formatted_output.contains("Dolrus desktop GBA launch completed."));
        assert!(formatted_output.contains("\nviewer-status opened-in-default-browser"));
        assert!(formatted_output.contains("\nheadless-output\nPublished frames: 1."));
    }

    #[test]
    fn format_gba_browse_status_surface_opened_reports_the_browser_opened_status() {
        let browse_catalog = AppDesktopGbaBrowseCatalog {
            rom_entries: vec![
                AppDesktopGbaBrowseEntry {
                    cartridge_rom_file_name: "Golden Sun.gba".to_owned(),
                    cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
                    cartridge_save_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"),
                    cartridge_save_file_exists: false,
                },
                AppDesktopGbaBrowseEntry {
                    cartridge_rom_file_name: "Metroid Fusion.gba".to_owned(),
                    cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"),
                    cartridge_save_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.sav"),
                    cartridge_save_file_exists: true,
                },
            ],
        };

        let formatted_output = format_gba_browse_status_surface_opened(&browse_catalog, Path::new("C:/Projects/Dolrus/captures/app-desktop-gba-browse.html"));

        assert!(formatted_output.contains("Dolrus desktop GBA browse surface opened."));
        assert!(formatted_output.contains("\nGBA ROMs: 2."));
        assert!(formatted_output.contains("\nSaves present: 1."));
        assert!(formatted_output.contains("\nhtml-browse-surface path=C:/Projects/Dolrus/captures/app-desktop-gba-browse.html"));
        assert!(formatted_output.contains("\nbrowse-surface-status opened-in-default-browser"));
        assert!(formatted_output.ends_with("No GBA launch requested."));
    }
}
