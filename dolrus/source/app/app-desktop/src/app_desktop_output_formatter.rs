use std::fmt::Write as _;

use crate::{AppDesktopGbaBrowseCatalog, AppDesktopGbaLaunchPlan, build_gba_headless_bridge_command_line};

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

pub fn format_gba_launch_plan(launch_plan: &AppDesktopGbaLaunchPlan) -> String {
    let mut formatted_output = String::new();
    let _ = write!(
        formatted_output,
        "Dolrus desktop GBA open plan.\nGBA consoles: {}.\nhtml-viewer-output path={}",
        launch_plan.console_launch_plans().len(),
        launch_plan.html_viewer_output_file_path().display(),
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

    formatted_output
}

pub fn format_gba_launch_execution(
    launch_plan: &AppDesktopGbaLaunchPlan,
    headless_output: &str,
) -> String {
    let mut formatted_output = String::new();
    let _ = write!(
        formatted_output,
        "Dolrus desktop GBA launch completed.\nGBA consoles: {}.\nhtml-viewer-output path={}",
        launch_plan.console_launch_plans().len(),
        launch_plan.html_viewer_output_file_path().display(),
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

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use crate::{
        AppDesktopGbaBrowseCatalog, AppDesktopGbaBrowseEntry, AppDesktopGbaConsoleLaunchPlan, AppDesktopGbaLaunchPlan, format_gba_browse_catalog,
        format_gba_launch_execution, format_gba_launch_plan,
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
    fn format_gba_launch_plan_reports_the_current_headless_bridge_command() {
        let launch_plan = AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba_bios.bin"),
                cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
                cartridge_save_output_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"),
            }],
            html_viewer_output_file_path: PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"),
        };

        let formatted_output = format_gba_launch_plan(&launch_plan);

        assert!(formatted_output.contains("Dolrus desktop GBA open plan."));
        assert!(formatted_output.contains("\nlaunch-console console=0 bios=C:/Projects/Dolrus/game_library/gba_bios.bin"));
        assert!(
            formatted_output.contains(
                "\nheadless-launch cargo run -q -p app-headless -- gba-linked-run --gba-count 1 --render-html-file C:/Projects/Dolrus/captures/app-desktop-gba-session.html"
            )
        );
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
            "Published frames: 1.\nhtml-viewer-output path=C:/Projects/Dolrus/captures/app-desktop-gba-session.html",
        );

        assert!(formatted_output.contains("Dolrus desktop GBA launch completed."));
        assert!(formatted_output.contains("\nheadless-output\nPublished frames: 1."));
    }
}
