use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use common_errors::DolrusError;
use eframe::egui::{self, ColorImage, RichText, TextureHandle, Vec2};
use platform_file_dialog::pick_gba_rom_file_paths;

use crate::app_desktop_headless_bridge::build_gba_headless_bridge_command_line;
use crate::{
    AppDesktopGbaBitmapCapture, AppDesktopGbaBrowseCatalog, AppDesktopGbaLaunchPlan, build_gba_open_launch_plan,
    execute_gba_launch_plan_through_headless_bridge, load_gba_bitmap_capture_from_file, load_gba_game_library_browse_catalog,
};

const BROWSE_SHELL_WINDOW_TITLE: &str = "Dolrus Desktop";
const BROWSE_SHELL_DEFAULT_VIEWPORT_SIZE: [f32; 2] = [1280.0, 900.0];
const BROWSE_SHELL_MIN_VIEWPORT_SIZE: [f32; 2] = [960.0, 720.0];

pub fn show_gba_browse_shell_in_native_window(working_directory: &Path) -> Result<(), DolrusError> {
    let browse_catalog = load_gba_game_library_browse_catalog(working_directory)?;
    let working_directory_for_app = working_directory.to_path_buf();
    let working_directory_for_error = working_directory_for_app.clone();
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(BROWSE_SHELL_DEFAULT_VIEWPORT_SIZE)
            .with_min_inner_size(BROWSE_SHELL_MIN_VIEWPORT_SIZE),
        ..Default::default()
    };

    eframe::run_native(
        BROWSE_SHELL_WINDOW_TITLE,
        native_options,
        Box::new(move |_creation_context| Ok(Box::new(AppDesktopGbaBrowseShellApp::new(working_directory_for_app, browse_catalog)))),
    )
    .map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not open the native GBA browse shell from '{}': {error}",
            working_directory_for_error.display()
        ))
    })
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct AppDesktopGbaBrowseShellLaunchResult {
    launch_plan: AppDesktopGbaLaunchPlan,
    headless_output: String,
    bitmap_capture: AppDesktopGbaBitmapCapture,
}

struct AppDesktopGbaBrowseShellApp {
    working_directory: PathBuf,
    browse_catalog: AppDesktopGbaBrowseCatalog,
    selected_repo_rom_file_paths: BTreeSet<PathBuf>,
    last_launch_result: Option<AppDesktopGbaBrowseShellLaunchResult>,
    last_error_message: Option<String>,
    pending_launch_receiver: Option<Receiver<Result<AppDesktopGbaBrowseShellLaunchResult, DolrusError>>>,
    texture: Option<TextureHandle>,
}

impl AppDesktopGbaBrowseShellApp {
    fn new(
        working_directory: PathBuf,
        browse_catalog: AppDesktopGbaBrowseCatalog,
    ) -> Self {
        Self {
            working_directory,
            browse_catalog,
            selected_repo_rom_file_paths: BTreeSet::new(),
            last_launch_result: None,
            last_error_message: None,
            pending_launch_receiver: None,
            texture: None,
        }
    }

    fn refresh_browse_catalog(&mut self) -> Result<(), DolrusError> {
        self.browse_catalog = load_gba_game_library_browse_catalog(&self.working_directory)?;
        retain_selected_repo_rom_file_paths_in_catalog(&mut self.selected_repo_rom_file_paths, &self.browse_catalog);
        Ok(())
    }

    fn launch_selected_repo_roms(&mut self) {
        let selected_rom_file_paths = build_selected_repo_rom_file_paths(&self.browse_catalog, &self.selected_repo_rom_file_paths);
        if selected_rom_file_paths.is_empty() {
            self.last_error_message = Some("Select at least one repo GBA ROM before launching.".to_owned());
            return;
        }

        self.start_launch_for_selected_rom_file_paths(selected_rom_file_paths);
    }

    fn launch_direct_rom_file_picker_selection(&mut self) {
        match pick_gba_rom_file_paths(&self.working_directory) {
            Ok(Some(selected_rom_file_paths)) => self.start_launch_for_selected_rom_file_paths(selected_rom_file_paths),
            Ok(None) => {}
            Err(error) => self.last_error_message = Some(error.message().to_owned()),
        }
    }

    fn start_launch_for_selected_rom_file_paths(
        &mut self,
        selected_rom_file_paths: Vec<PathBuf>,
    ) {
        if self.pending_launch_receiver.is_some() {
            self.last_error_message = Some("A GBA launch is already running in the native browse shell.".to_owned());
            return;
        }

        let launch_plan = match build_gba_open_launch_plan(&self.working_directory, &selected_rom_file_paths, None) {
            Ok(launch_plan) => launch_plan,
            Err(error) => {
                self.last_error_message = Some(error.message().to_owned());
                return;
            }
        };

        self.last_error_message = None;

        let working_directory = self.working_directory.clone();
        let (launch_result_sender, launch_result_receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let launch_result = execute_gba_launch_plan_and_load_bitmap_capture(&working_directory, launch_plan);
            let _ = launch_result_sender.send(launch_result);
        });
        self.pending_launch_receiver = Some(launch_result_receiver);
    }

    fn poll_pending_launch_result(
        &mut self,
        context: &egui::Context,
    ) {
        let Some(pending_launch_receiver) = self.pending_launch_receiver.as_ref() else {
            return;
        };

        match pending_launch_receiver.try_recv() {
            Ok(Ok(launch_result)) => {
                self.last_error_message = None;
                self.last_launch_result = Some(launch_result);
                self.pending_launch_receiver = None;
                self.texture = None;
                context.request_repaint();
            }
            Ok(Err(error)) => {
                self.last_error_message = Some(error.message().to_owned());
                self.pending_launch_receiver = None;
                context.request_repaint();
            }
            Err(TryRecvError::Empty) => {
                context.request_repaint_after(Duration::from_millis(50));
            }
            Err(TryRecvError::Disconnected) => {
                self.last_error_message = Some("The native browse shell lost its background GBA launch worker.".to_owned());
                self.pending_launch_receiver = None;
                context.request_repaint();
            }
        }
    }

    fn status_line(&self) -> String {
        build_browse_shell_status_line(
            self.pending_launch_receiver.is_some(),
            self.last_launch_result.as_ref(),
            self.last_error_message.as_deref(),
        )
    }

    fn select_all_repo_roms(&mut self) {
        self.selected_repo_rom_file_paths = self
            .browse_catalog
            .rom_entries()
            .iter()
            .map(|browse_entry| browse_entry.cartridge_rom_file_path().to_path_buf())
            .collect();
    }

    fn texture_handle(
        &mut self,
        context: &egui::Context,
    ) -> Option<&TextureHandle> {
        if self.texture.is_none() {
            let bitmap_capture = self
                .last_launch_result
                .as_ref()
                .map(|launch_result| &launch_result.bitmap_capture)?;
            let color_image = ColorImage::from_rgba_unmultiplied([bitmap_capture.width(), bitmap_capture.height()], bitmap_capture.rgba_bytes());
            self.texture = Some(context.load_texture("gba-browse-shell-bitmap-capture", color_image, egui::TextureOptions::NEAREST));
        }

        self.texture.as_ref()
    }

    fn show_toolbar(
        &mut self,
        context: &egui::Context,
    ) {
        egui::TopBottomPanel::top("gba-browse-shell-toolbar").show(context, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading("Dolrus GBA Desktop");
                ui.separator();
                ui.label(format!("Repo ROMs: {}", self.browse_catalog.rom_entries().len()));
                ui.separator();
                ui.label(format!("Selected: {}", self.selected_repo_rom_file_paths.len()));
            });

            ui.horizontal_wrapped(|ui| {
                let launch_in_progress = self.pending_launch_receiver.is_some();

                if ui
                    .add_enabled(
                        !launch_in_progress && !self.browse_catalog.rom_entries().is_empty(),
                        egui::Button::new("Refresh Library"),
                    )
                    .clicked()
                {
                    if let Err(error) = self.refresh_browse_catalog() {
                        self.last_error_message = Some(error.message().to_owned());
                    }
                }

                if ui
                    .add_enabled(
                        !launch_in_progress && !self.browse_catalog.rom_entries().is_empty(),
                        egui::Button::new("Select All"),
                    )
                    .clicked()
                {
                    self.select_all_repo_roms();
                }

                if ui
                    .add_enabled(
                        !launch_in_progress && !self.selected_repo_rom_file_paths.is_empty(),
                        egui::Button::new("Clear Selection"),
                    )
                    .clicked()
                {
                    self.selected_repo_rom_file_paths.clear();
                }

                if ui
                    .add_enabled(
                        !launch_in_progress && !self.selected_repo_rom_file_paths.is_empty(),
                        egui::Button::new("Open Selected"),
                    )
                    .clicked()
                {
                    self.launch_selected_repo_roms();
                }

                if ui
                    .add_enabled(!launch_in_progress, egui::Button::new("Open ROM Files"))
                    .clicked()
                {
                    self.launch_direct_rom_file_picker_selection();
                }
            });

            ui.label(self.status_line());
        });
    }

    fn show_browse_catalog(
        &mut self,
        context: &egui::Context,
    ) {
        egui::SidePanel::left("gba-browse-shell-library")
            .default_width(360.0)
            .resizable(true)
            .show(context, |ui| {
                ui.heading("Game Library");

                if self.browse_catalog.rom_entries().is_empty() {
                    ui.label("No repo GBA ROMs are currently available.");
                    ui.label("Use 'Open ROM Files' to launch ROMs outside the game library.");
                    return;
                }

                egui::ScrollArea::vertical().show(ui, |ui| {
                    for browse_entry in self.browse_catalog.rom_entries() {
                        let rom_file_path = browse_entry.cartridge_rom_file_path().to_path_buf();
                        let mut selected = self.selected_repo_rom_file_paths.contains(&rom_file_path);
                        ui.group(|ui| {
                            if ui
                                .checkbox(&mut selected, browse_entry.cartridge_rom_file_name())
                                .changed()
                            {
                                if selected {
                                    self.selected_repo_rom_file_paths.insert(rom_file_path.clone());
                                } else {
                                    self.selected_repo_rom_file_paths.remove(&rom_file_path);
                                }
                            }

                            let save_status = if browse_entry.cartridge_save_file_exists() { "present" } else { "missing" };
                            ui.small(format!("Save: {save_status}"));
                            ui.monospace(browse_entry.cartridge_rom_file_path().display().to_string());
                            ui.monospace(browse_entry.cartridge_save_file_path().display().to_string());
                        });
                    }
                });
            });
    }

    fn show_capture_panel(
        &mut self,
        context: &egui::Context,
    ) {
        egui::CentralPanel::default().show(context, |ui| {
            let Some(texture_handle) = self.texture_handle(context).cloned() else {
                ui.centered_and_justified(|ui| {
                    ui.vertical_centered(|ui| {
                        ui.heading("No Capture Yet");
                        ui.label("Select repo ROMs or open ROM files to launch a GBA session.");
                        ui.label("The latest published bitmap capture will appear here after the headless bridge completes.");
                    });
                });
                return;
            };

            let bitmap_capture = &self
                .last_launch_result
                .as_ref()
                .expect("bitmap texture should only exist when a launch result exists")
                .bitmap_capture;
            ui.heading("Latest Capture");
            ui.label(format!("{} x {} pixels", bitmap_capture.width(), bitmap_capture.height()));
            ui.monospace(bitmap_capture.file_path().display().to_string());
            ui.separator();

            let available_size = ui.available_size();
            let bitmap_size = fit_bitmap_into_available_space(available_size, bitmap_capture.width(), bitmap_capture.height());
            let sized_texture = egui::load::SizedTexture::from_handle(&texture_handle);
            let image = egui::Image::from_texture(sized_texture).fit_to_exact_size(bitmap_size);

            ui.centered_and_justified(|ui| {
                ui.add(image);
            });
        });
    }

    fn show_launch_details(
        &mut self,
        context: &egui::Context,
    ) {
        egui::TopBottomPanel::bottom("gba-browse-shell-launch-details")
            .resizable(true)
            .default_height(190.0)
            .show(context, |ui| {
                ui.heading("Launch Details");

                if let Some(error_message) = &self.last_error_message {
                    ui.colored_label(ui.visuals().error_fg_color, RichText::new(error_message));
                }

                let Some(last_launch_result) = &self.last_launch_result else {
                    ui.label("No completed GBA launch has been recorded in this window yet.");
                    return;
                };

                ui.label(format!("GBA consoles: {}.", last_launch_result.launch_plan.console_launch_plans().len()));
                ui.monospace(build_gba_headless_bridge_command_line(&last_launch_result.launch_plan));
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if last_launch_result.headless_output.is_empty() {
                        ui.label("The headless bridge completed without stdout output.");
                    } else {
                        ui.monospace(&last_launch_result.headless_output);
                    }
                });
            });
    }
}

impl eframe::App for AppDesktopGbaBrowseShellApp {
    fn update(
        &mut self,
        context: &egui::Context,
        _frame: &mut eframe::Frame,
    ) {
        self.poll_pending_launch_result(context);
        self.show_toolbar(context);
        self.show_browse_catalog(context);
        self.show_launch_details(context);
        self.show_capture_panel(context);
    }
}

fn build_selected_repo_rom_file_paths(
    browse_catalog: &AppDesktopGbaBrowseCatalog,
    selected_repo_rom_file_paths: &BTreeSet<PathBuf>,
) -> Vec<PathBuf> {
    browse_catalog
        .rom_entries()
        .iter()
        .filter(|browse_entry| selected_repo_rom_file_paths.contains(browse_entry.cartridge_rom_file_path()))
        .map(|browse_entry| browse_entry.cartridge_rom_file_path().to_path_buf())
        .collect()
}

fn retain_selected_repo_rom_file_paths_in_catalog(
    selected_repo_rom_file_paths: &mut BTreeSet<PathBuf>,
    browse_catalog: &AppDesktopGbaBrowseCatalog,
) {
    let current_catalog_rom_file_paths = browse_catalog
        .rom_entries()
        .iter()
        .map(|browse_entry| browse_entry.cartridge_rom_file_path().to_path_buf())
        .collect::<BTreeSet<_>>();
    selected_repo_rom_file_paths.retain(|selected_rom_file_path| current_catalog_rom_file_paths.contains(selected_rom_file_path));
}

fn build_browse_shell_status_line(
    launch_in_progress: bool,
    last_launch_result: Option<&AppDesktopGbaBrowseShellLaunchResult>,
    last_error_message: Option<&str>,
) -> String {
    if launch_in_progress {
        return "Launching the selected GBA session through app-headless...".to_owned();
    }

    if let Some(error_message) = last_error_message {
        return format!("Last error: {error_message}");
    }

    if let Some(last_launch_result) = last_launch_result {
        return format!(
            "Showing {} x {} pixels from '{}'.",
            last_launch_result.bitmap_capture.width(),
            last_launch_result.bitmap_capture.height(),
            last_launch_result.bitmap_capture.file_path().display()
        );
    }

    "Select repo ROMs or open ROM files to launch a GBA session.".to_owned()
}

fn execute_gba_launch_plan_and_load_bitmap_capture(
    working_directory: &Path,
    launch_plan: AppDesktopGbaLaunchPlan,
) -> Result<AppDesktopGbaBrowseShellLaunchResult, DolrusError> {
    execute_gba_launch_plan_and_load_bitmap_capture_with_executor(
        working_directory,
        launch_plan,
        execute_gba_launch_plan_through_headless_bridge,
        load_gba_bitmap_capture_from_file,
    )
}

fn execute_gba_launch_plan_and_load_bitmap_capture_with_executor<HeadlessBridgeExecutor, BitmapCaptureLoader>(
    working_directory: &Path,
    launch_plan: AppDesktopGbaLaunchPlan,
    headless_bridge_executor: HeadlessBridgeExecutor,
    bitmap_capture_loader: BitmapCaptureLoader,
) -> Result<AppDesktopGbaBrowseShellLaunchResult, DolrusError>
where
    HeadlessBridgeExecutor: FnOnce(&Path, &AppDesktopGbaLaunchPlan) -> Result<String, DolrusError>,
    BitmapCaptureLoader: FnOnce(&Path) -> Result<AppDesktopGbaBitmapCapture, DolrusError>,
{
    let headless_output = headless_bridge_executor(working_directory, &launch_plan)?;
    let bitmap_capture = bitmap_capture_loader(launch_plan.bitmap_output_file_path())?;

    Ok(AppDesktopGbaBrowseShellLaunchResult {
        launch_plan,
        headless_output,
        bitmap_capture,
    })
}

fn fit_bitmap_into_available_space(
    available_size: Vec2,
    bitmap_width: usize,
    bitmap_height: usize,
) -> Vec2 {
    let width_scale = available_size.x / bitmap_width as f32;
    let height_scale = available_size.y / bitmap_height as f32;
    let scale = width_scale.min(height_scale).max(1.0);

    Vec2::new(bitmap_width as f32 * scale, bitmap_height as f32 * scale)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    use common_errors::DolrusError;

    use super::{
        AppDesktopGbaBrowseShellLaunchResult, build_browse_shell_status_line, build_selected_repo_rom_file_paths,
        execute_gba_launch_plan_and_load_bitmap_capture_with_executor, retain_selected_repo_rom_file_paths_in_catalog,
    };
    use crate::{AppDesktopGbaBitmapCapture, AppDesktopGbaBrowseCatalog, AppDesktopGbaBrowseEntry, AppDesktopGbaConsoleLaunchPlan, AppDesktopGbaLaunchPlan};

    #[test]
    fn build_selected_repo_rom_file_paths_preserves_browse_catalog_order() {
        let browse_catalog = build_test_browse_catalog();
        let selected_repo_rom_file_paths = BTreeSet::from([
            PathBuf::from("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"),
            PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
        ]);

        let selected_rom_file_paths = build_selected_repo_rom_file_paths(&browse_catalog, &selected_repo_rom_file_paths);

        assert_eq!(
            selected_rom_file_paths,
            vec![
                PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
                PathBuf::from("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"),
            ]
        );
    }

    #[test]
    fn retain_selected_repo_rom_file_paths_in_catalog_drops_removed_entries() {
        let browse_catalog = AppDesktopGbaBrowseCatalog {
            rom_entries: vec![AppDesktopGbaBrowseEntry {
                cartridge_rom_file_name: "Golden Sun.gba".to_owned(),
                cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
                cartridge_save_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"),
                cartridge_save_file_exists: false,
            }],
        };
        let mut selected_repo_rom_file_paths = BTreeSet::from([
            PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
            PathBuf::from("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"),
        ]);

        retain_selected_repo_rom_file_paths_in_catalog(&mut selected_repo_rom_file_paths, &browse_catalog);

        assert_eq!(
            selected_repo_rom_file_paths,
            BTreeSet::from([PathBuf::from(
                "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"
            )])
        );
    }

    #[test]
    fn build_browse_shell_status_line_prefers_launching_then_error_then_capture_summary() {
        let launch_result = build_test_launch_result();

        assert_eq!(
            build_browse_shell_status_line(true, Some(&launch_result), Some("ignored")),
            "Launching the selected GBA session through app-headless..."
        );
        assert_eq!(
            build_browse_shell_status_line(false, Some(&launch_result), Some("launch failed")),
            "Last error: launch failed"
        );
        assert_eq!(
            build_browse_shell_status_line(false, Some(&launch_result), None),
            "Showing 480 x 320 pixels from 'C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp'."
        );
    }

    #[test]
    fn execute_gba_launch_plan_and_load_bitmap_capture_runs_the_headless_bridge_before_loading_the_bitmap_capture() {
        let launch_plan = build_test_launch_plan();
        let launch_result = execute_gba_launch_plan_and_load_bitmap_capture_with_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            launch_plan.clone(),
            |working_directory, received_launch_plan| {
                assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
                assert_eq!(received_launch_plan, &launch_plan);
                Ok("Published frames: 2.".to_owned())
            },
            |bitmap_file_path| {
                assert_eq!(bitmap_file_path, Path::new("C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp"));
                Ok(AppDesktopGbaBitmapCapture::new_for_tests(
                    bitmap_file_path.to_path_buf(),
                    480,
                    320,
                    vec![0u8; 480 * 320 * 4],
                ))
            },
        )
        .unwrap();

        assert_eq!(launch_result.launch_plan, launch_plan);
        assert_eq!(launch_result.headless_output, "Published frames: 2.");
        assert_eq!(launch_result.bitmap_capture.width(), 480);
        assert_eq!(launch_result.bitmap_capture.height(), 320);
    }

    #[test]
    fn execute_gba_launch_plan_and_load_bitmap_capture_propagates_bitmap_load_failures() {
        let error = execute_gba_launch_plan_and_load_bitmap_capture_with_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            build_test_launch_plan(),
            |_working_directory, _received_launch_plan| Ok("Published frames: 1.".to_owned()),
            |_bitmap_file_path| Err(DolrusError::new("bitmap load failed")),
        )
        .unwrap_err();

        assert_eq!(error.message(), "bitmap load failed");
    }

    fn build_test_browse_catalog() -> AppDesktopGbaBrowseCatalog {
        AppDesktopGbaBrowseCatalog {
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
        }
    }

    fn build_test_launch_plan() -> AppDesktopGbaLaunchPlan {
        AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![
                AppDesktopGbaConsoleLaunchPlan {
                    console_index: 0,
                    bios_file_path: "C:/Projects/Dolrus/game_library/gba_bios.bin".into(),
                    cartridge_rom_file_path: "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba".into(),
                    cartridge_save_output_file_path: "C:/Projects/Dolrus/game_library/gba/Golden Sun.sav".into(),
                },
                AppDesktopGbaConsoleLaunchPlan {
                    console_index: 1,
                    bios_file_path: "C:/Projects/Dolrus/game_library/gba_bios.bin".into(),
                    cartridge_rom_file_path: "C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba".into(),
                    cartridge_save_output_file_path: "C:/Projects/Dolrus/game_library/gba/Metroid Fusion.sav".into(),
                },
            ],
            bitmap_output_file_path: "C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp".into(),
        }
    }

    fn build_test_launch_result() -> AppDesktopGbaBrowseShellLaunchResult {
        AppDesktopGbaBrowseShellLaunchResult {
            launch_plan: build_test_launch_plan(),
            headless_output: "Published frames: 2.".to_owned(),
            bitmap_capture: AppDesktopGbaBitmapCapture::new_for_tests(
                "C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp".into(),
                480,
                320,
                vec![0u8; 480 * 320 * 4],
            ),
        }
    }
}
