use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use common_errors::DolrusError;
use eframe::egui::{self, ColorImage, RichText, TextureHandle, Vec2};
use platform_file_dialog::pick_gba_rom_file_paths;

use crate::app_desktop_gba_cli_command::{
    build_direct_gba_multi_open_command_line, build_gba_launch_plan_retry_command_line, build_repo_gba_multi_open_command_line,
};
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

#[derive(Clone, Debug, Eq, PartialEq)]
struct AppDesktopGbaBrowseShellCommandLine {
    label: &'static str,
    command_line: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct AppDesktopGbaBrowseShellCommandPreview {
    selection_summary_lines: Vec<String>,
    command_lines: Vec<AppDesktopGbaBrowseShellCommandLine>,
    preview_message: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum AppDesktopGbaBrowseShellStagedSelectionSource {
    RepoSelection,
    PickedFiles,
}

struct AppDesktopGbaBrowseShellApp {
    working_directory: PathBuf,
    browse_catalog: AppDesktopGbaBrowseCatalog,
    selected_repo_rom_file_paths: BTreeSet<PathBuf>,
    selected_direct_rom_file_paths: Vec<PathBuf>,
    active_staged_selection_source: Option<AppDesktopGbaBrowseShellStagedSelectionSource>,
    last_attempted_launch_plan: Option<AppDesktopGbaLaunchPlan>,
    last_launch_result: Option<AppDesktopGbaBrowseShellLaunchResult>,
    last_error_message: Option<String>,
    last_copied_command_label: Option<&'static str>,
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
            selected_direct_rom_file_paths: Vec::new(),
            active_staged_selection_source: None,
            last_attempted_launch_plan: None,
            last_launch_result: None,
            last_error_message: None,
            last_copied_command_label: None,
            pending_launch_receiver: None,
            texture: None,
        }
    }

    fn refresh_browse_catalog(&mut self) -> Result<(), DolrusError> {
        self.browse_catalog = load_gba_game_library_browse_catalog(&self.working_directory)?;
        retain_selected_repo_rom_file_paths_in_catalog(&mut self.selected_repo_rom_file_paths, &self.browse_catalog);
        self.refresh_active_staged_selection_source();
        Ok(())
    }

    fn launch_selected_repo_roms(&mut self) {
        let selected_rom_file_paths = build_selected_repo_rom_file_paths(&self.browse_catalog, &self.selected_repo_rom_file_paths);
        if selected_rom_file_paths.is_empty() {
            self.last_error_message = Some("Select at least one repo GBA ROM before launching.".to_owned());
            return;
        }

        self.set_active_staged_selection_source(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection);
        self.start_launch_for_selected_rom_file_paths(selected_rom_file_paths);
    }

    fn pick_direct_rom_file_selection(&mut self) {
        match pick_gba_rom_file_paths(&self.working_directory) {
            Ok(Some(selected_rom_file_paths)) => {
                self.selected_direct_rom_file_paths = selected_rom_file_paths;
                self.set_active_staged_selection_source(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles);
                self.last_error_message = None;
                self.last_copied_command_label = None;
            }
            Ok(None) => {}
            Err(error) => self.last_error_message = Some(error.message().to_owned()),
        }
    }

    fn launch_selected_direct_rom_files(&mut self) {
        if self.selected_direct_rom_file_paths.is_empty() {
            self.last_error_message = Some("Pick at least one direct GBA ROM file before launching.".to_owned());
            return;
        }

        self.set_active_staged_selection_source(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles);
        self.start_launch_for_selected_rom_file_paths(self.selected_direct_rom_file_paths.clone());
    }

    fn remove_selected_direct_rom_file_path(
        &mut self,
        removed_rom_file_path: &Path,
    ) {
        self.selected_direct_rom_file_paths
            .retain(|selected_rom_file_path| selected_rom_file_path != removed_rom_file_path);
        self.refresh_active_staged_selection_source();
        self.last_copied_command_label = None;
    }

    fn move_selected_direct_rom_file_path(
        &mut self,
        source_console_index: usize,
        destination_console_index: usize,
    ) {
        if source_console_index >= self.selected_direct_rom_file_paths.len()
            || destination_console_index >= self.selected_direct_rom_file_paths.len()
            || source_console_index == destination_console_index
        {
            return;
        }

        let moved_rom_file_path = self.selected_direct_rom_file_paths.remove(source_console_index);
        self.selected_direct_rom_file_paths
            .insert(destination_console_index, moved_rom_file_path);
        self.last_copied_command_label = None;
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

        self.last_attempted_launch_plan = Some(launch_plan.clone());
        self.last_error_message = None;
        self.last_copied_command_label = None;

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

    fn active_staged_selection_source(&self) -> Option<AppDesktopGbaBrowseShellStagedSelectionSource> {
        resolve_active_staged_selection_source(
            self.active_staged_selection_source,
            !self.selected_repo_rom_file_paths.is_empty(),
            !self.selected_direct_rom_file_paths.is_empty(),
        )
    }

    fn refresh_active_staged_selection_source(&mut self) {
        self.active_staged_selection_source = resolve_active_staged_selection_source(
            self.active_staged_selection_source,
            !self.selected_repo_rom_file_paths.is_empty(),
            !self.selected_direct_rom_file_paths.is_empty(),
        );
    }

    fn set_active_staged_selection_source(
        &mut self,
        staged_selection_source: AppDesktopGbaBrowseShellStagedSelectionSource,
    ) {
        self.active_staged_selection_source = resolve_active_staged_selection_source(
            Some(staged_selection_source),
            !self.selected_repo_rom_file_paths.is_empty(),
            !self.selected_direct_rom_file_paths.is_empty(),
        );
    }

    fn select_all_repo_roms(&mut self) {
        self.selected_repo_rom_file_paths = self
            .browse_catalog
            .rom_entries()
            .iter()
            .map(|browse_entry| browse_entry.cartridge_rom_file_path().to_path_buf())
            .collect();
        self.set_active_staged_selection_source(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection);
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
            let active_staged_selection_source = self.active_staged_selection_source();
            let repo_selection_is_staged = !self.selected_repo_rom_file_paths.is_empty();
            let picked_file_selection_is_staged = !self.selected_direct_rom_file_paths.is_empty();
            ui.horizontal_wrapped(|ui| {
                ui.heading("Dolrus GBA Desktop");
                ui.separator();
                ui.label(format!("Repo ROMs: {}", self.browse_catalog.rom_entries().len()));
                ui.separator();
                ui.label(format!("Repo selected: {}", self.selected_repo_rom_file_paths.len()));
                ui.separator();
                ui.label(format!("Picked files: {}", self.selected_direct_rom_file_paths.len()));
                ui.separator();
                ui.label(build_active_staged_selection_toolbar_label(active_staged_selection_source));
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
                    .add_enabled(!launch_in_progress && repo_selection_is_staged, egui::Button::new("Clear Selection"))
                    .clicked()
                {
                    self.selected_repo_rom_file_paths.clear();
                    self.set_active_staged_selection_source(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection);
                }

                if ui
                    .add_enabled(
                        !launch_in_progress
                            && should_show_make_active_button(
                                AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection,
                                active_staged_selection_source,
                                repo_selection_is_staged,
                                picked_file_selection_is_staged,
                            ),
                        egui::Button::new("Make Repo Active"),
                    )
                    .clicked()
                {
                    self.set_active_staged_selection_source(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection);
                }

                if ui
                    .add_enabled(
                        !launch_in_progress && repo_selection_is_staged,
                        egui::Button::new(build_launch_button_label(
                            AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection,
                            active_staged_selection_source,
                        )),
                    )
                    .clicked()
                {
                    self.launch_selected_repo_roms();
                }

                if ui
                    .add_enabled(!launch_in_progress, egui::Button::new("Pick ROM Files"))
                    .clicked()
                {
                    self.pick_direct_rom_file_selection();
                }

                if ui
                    .add_enabled(!launch_in_progress && picked_file_selection_is_staged, egui::Button::new("Clear Picked Files"))
                    .clicked()
                {
                    self.selected_direct_rom_file_paths.clear();
                    self.set_active_staged_selection_source(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles);
                }

                if ui
                    .add_enabled(
                        !launch_in_progress
                            && should_show_make_active_button(
                                AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles,
                                active_staged_selection_source,
                                repo_selection_is_staged,
                                picked_file_selection_is_staged,
                            ),
                        egui::Button::new("Make Picked Files Active"),
                    )
                    .clicked()
                {
                    self.set_active_staged_selection_source(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles);
                }

                if ui
                    .add_enabled(
                        !launch_in_progress && picked_file_selection_is_staged,
                        egui::Button::new(build_launch_button_label(
                            AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles,
                            active_staged_selection_source,
                        )),
                    )
                    .clicked()
                {
                    self.launch_selected_direct_rom_files();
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
                    ui.label("Use 'Pick ROM Files' to stage ROMs outside the game library.");
                } else {
                    let browse_entries = self.browse_catalog.rom_entries().to_vec();
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for browse_entry in browse_entries {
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
                                    self.set_active_staged_selection_source(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection);
                                }

                                let save_status = if browse_entry.cartridge_save_file_exists() { "present" } else { "missing" };
                                ui.small(format!("Save: {save_status}"));
                                ui.monospace(browse_entry.cartridge_rom_file_path().display().to_string());
                                ui.monospace(browse_entry.cartridge_save_file_path().display().to_string());
                            });
                        }
                    });
                }

                ui.separator();
                ui.heading("Picked ROM Files");
                ui.small("Console order here becomes the multi-console launch order for picked-file sessions.");

                if self.selected_direct_rom_file_paths.is_empty() {
                    ui.label("No direct GBA ROM files are currently staged.");
                    ui.label("Use 'Pick ROM Files' to select ROMs outside the repo game library.");
                    return;
                }

                let mut removed_rom_file_path = None;
                let mut moved_direct_rom_file = None;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (console_index, rom_file_path) in self.selected_direct_rom_file_paths.iter().enumerate() {
                        ui.group(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.strong(format!("Console {console_index}"));
                                if ui
                                    .add_enabled(console_index > 0, egui::Button::new("Move Up"))
                                    .clicked()
                                {
                                    moved_direct_rom_file = Some((console_index, console_index - 1));
                                }
                                if ui
                                    .add_enabled(console_index + 1 < self.selected_direct_rom_file_paths.len(), egui::Button::new("Move Down"))
                                    .clicked()
                                {
                                    moved_direct_rom_file = Some((console_index, console_index + 1));
                                }
                                if ui.small_button("Remove").clicked() {
                                    removed_rom_file_path = Some(rom_file_path.clone());
                                }
                            });
                            ui.monospace(rom_file_path.display().to_string());
                            ui.small(format!("Save output: {}", rom_file_path.with_extension("sav").display()));
                        });
                    }
                });
                if let Some(removed_rom_file_path) = removed_rom_file_path {
                    self.remove_selected_direct_rom_file_path(&removed_rom_file_path);
                }
                if let Some((source_console_index, destination_console_index)) = moved_direct_rom_file {
                    self.move_selected_direct_rom_file_path(source_console_index, destination_console_index);
                }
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
                        ui.label("Select repo ROMs or pick ROM files to launch a GBA session.");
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
                let active_staged_selection_source = self.active_staged_selection_source();
                ui.heading("Launch Details");

                if let Some(error_message) = &self.last_error_message {
                    ui.colored_label(ui.visuals().error_fg_color, RichText::new(error_message));
                }

                show_browse_shell_selection_summary(
                    ui,
                    &build_staged_selection_activity_lines(
                        active_staged_selection_source,
                        self.selected_repo_rom_file_paths.len(),
                        self.selected_direct_rom_file_paths.len(),
                    ),
                );

                let rendered_preview_section = show_active_browse_shell_command_preview_section(
                    ui,
                    context,
                    active_staged_selection_source,
                    &self.working_directory,
                    &self.browse_catalog,
                    &self.selected_repo_rom_file_paths,
                    &self.selected_direct_rom_file_paths,
                    &mut self.last_copied_command_label,
                );

                let command_lines = build_browse_shell_command_lines(self.last_attempted_launch_plan.as_ref());
                if !command_lines.is_empty() {
                    if rendered_preview_section {
                        ui.separator();
                    }
                    ui.label("Copy-ready commands for the most recent launch attempt.");
                    for command_line in command_lines {
                        show_browse_shell_command_line(ui, context, &command_line, &mut self.last_copied_command_label);
                    }
                }

                if let Some(last_copied_command_label) = self.last_copied_command_label {
                    ui.small(format!("Copied {last_copied_command_label} to the system clipboard."));
                }

                let Some(last_launch_result) = &self.last_launch_result else {
                    if self.last_attempted_launch_plan.is_some() {
                        ui.label("The most recent GBA launch attempt did not produce a capture in this window.");
                        return;
                    }
                    ui.label("No completed GBA launch has been recorded in this window yet.");
                    return;
                };

                ui.label(format!("GBA consoles: {}.", last_launch_result.launch_plan.console_launch_plans().len()));
                ui.monospace(
                    last_launch_result
                        .bitmap_capture
                        .file_path()
                        .display()
                        .to_string(),
                );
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

fn build_selected_repo_rom_queries<'browse_catalog>(
    browse_catalog: &'browse_catalog AppDesktopGbaBrowseCatalog,
    selected_repo_rom_file_paths: &BTreeSet<PathBuf>,
) -> Vec<&'browse_catalog str> {
    browse_catalog
        .rom_entries()
        .iter()
        .filter(|browse_entry| selected_repo_rom_file_paths.contains(browse_entry.cartridge_rom_file_path()))
        .map(|browse_entry| browse_entry.cartridge_rom_file_name())
        .collect()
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

    "Select repo ROMs or pick ROM files to launch a GBA session.".to_owned()
}

fn resolve_active_staged_selection_source(
    active_staged_selection_source: Option<AppDesktopGbaBrowseShellStagedSelectionSource>,
    repo_selection_is_staged: bool,
    picked_file_selection_is_staged: bool,
) -> Option<AppDesktopGbaBrowseShellStagedSelectionSource> {
    match (repo_selection_is_staged, picked_file_selection_is_staged) {
        (false, false) => None,
        (true, false) => Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection),
        (false, true) => Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles),
        (true, true) => Some(active_staged_selection_source.unwrap_or(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection)),
    }
}

fn build_active_staged_selection_toolbar_label(active_staged_selection_source: Option<AppDesktopGbaBrowseShellStagedSelectionSource>) -> &'static str {
    match active_staged_selection_source {
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection) => "Active staged: repo selection",
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles) => "Active staged: picked-file selection",
        None => "Active staged: none",
    }
}

fn build_launch_button_label(
    launch_source: AppDesktopGbaBrowseShellStagedSelectionSource,
    active_staged_selection_source: Option<AppDesktopGbaBrowseShellStagedSelectionSource>,
) -> &'static str {
    match (launch_source, active_staged_selection_source) {
        (AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection, Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection)) => {
            "Open Selected (Active)"
        }
        (AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection, _) => "Open Selected",
        (AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles, Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles)) => {
            "Open Picked Files (Active)"
        }
        (AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles, _) => "Open Picked Files",
    }
}

fn should_show_make_active_button(
    launch_source: AppDesktopGbaBrowseShellStagedSelectionSource,
    active_staged_selection_source: Option<AppDesktopGbaBrowseShellStagedSelectionSource>,
    repo_selection_is_staged: bool,
    picked_file_selection_is_staged: bool,
) -> bool {
    if !repo_selection_is_staged || !picked_file_selection_is_staged {
        return false;
    }

    active_staged_selection_source != Some(launch_source)
}

fn build_staged_selection_activity_lines(
    active_staged_selection_source: Option<AppDesktopGbaBrowseShellStagedSelectionSource>,
    selected_repo_rom_count: usize,
    selected_direct_rom_file_count: usize,
) -> Vec<String> {
    match active_staged_selection_source {
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection) => vec![
            format!(
                "Active staged source: repo selection ({} GBA console{}).",
                selected_repo_rom_count,
                plural_suffix(selected_repo_rom_count),
            ),
            format!(
                "Use '{}' to launch the active repo selection.",
                build_launch_button_label(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection, active_staged_selection_source,)
            ),
        ],
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles) => vec![
            format!(
                "Active staged source: picked-file selection ({} GBA console{}).",
                selected_direct_rom_file_count,
                plural_suffix(selected_direct_rom_file_count),
            ),
            format!(
                "Use '{}' to launch the active picked-file selection.",
                build_launch_button_label(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles, active_staged_selection_source,)
            ),
        ],
        None => vec![
            "No GBA selection is currently staged for launch.".to_owned(),
            "Select repo ROMs or pick ROM files to prepare a launch.".to_owned(),
        ],
    }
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

fn build_selected_repo_command_preview(
    working_directory: &Path,
    browse_catalog: &AppDesktopGbaBrowseCatalog,
    selected_repo_rom_file_paths: &BTreeSet<PathBuf>,
) -> AppDesktopGbaBrowseShellCommandPreview {
    let selected_repo_rom_queries = build_selected_repo_rom_queries(browse_catalog, selected_repo_rom_file_paths);
    if selected_repo_rom_queries.is_empty() {
        return AppDesktopGbaBrowseShellCommandPreview {
            selection_summary_lines: Vec::new(),
            command_lines: Vec::new(),
            preview_message: None,
        };
    }

    let mut selection_summary_lines = build_selection_source_summary_lines(
        "Current repo selection",
        &selected_repo_rom_queries
            .iter()
            .map(|rom_query| (*rom_query).to_owned())
            .collect::<Vec<_>>(),
    );
    let mut command_lines = vec![AppDesktopGbaBrowseShellCommandLine {
        label: "desktop-selection",
        command_line: build_repo_gba_multi_open_command_line(&selected_repo_rom_queries),
    }];
    let selected_repo_rom_paths = build_selected_repo_rom_file_paths(browse_catalog, selected_repo_rom_file_paths);
    let preview_message = match build_gba_open_launch_plan(working_directory, &selected_repo_rom_paths, None) {
        Ok(launch_plan) => {
            selection_summary_lines = build_launch_plan_selection_summary_lines("Current repo selection", &launch_plan);
            command_lines.push(AppDesktopGbaBrowseShellCommandLine {
                label: "headless-selection",
                command_line: build_gba_headless_bridge_command_line(&launch_plan),
            });
            None
        }
        Err(error) => Some(format!("Current selection headless preview unavailable: {}", error.message())),
    };

    AppDesktopGbaBrowseShellCommandPreview {
        selection_summary_lines,
        command_lines,
        preview_message,
    }
}

fn build_selected_direct_rom_file_command_preview(
    working_directory: &Path,
    selected_direct_rom_file_paths: &[PathBuf],
) -> AppDesktopGbaBrowseShellCommandPreview {
    if selected_direct_rom_file_paths.is_empty() {
        return AppDesktopGbaBrowseShellCommandPreview {
            selection_summary_lines: Vec::new(),
            command_lines: Vec::new(),
            preview_message: None,
        };
    }

    let mut selection_summary_lines = build_selection_source_summary_lines(
        "Current picked-file selection",
        &selected_direct_rom_file_paths
            .iter()
            .map(|rom_file_path| rom_file_path.display().to_string())
            .collect::<Vec<_>>(),
    );
    let mut command_lines = vec![AppDesktopGbaBrowseShellCommandLine {
        label: "desktop-picked-files",
        command_line: build_direct_gba_multi_open_command_line(selected_direct_rom_file_paths),
    }];
    let preview_message = match build_gba_open_launch_plan(working_directory, selected_direct_rom_file_paths, None) {
        Ok(launch_plan) => {
            selection_summary_lines = build_launch_plan_selection_summary_lines("Current picked-file selection", &launch_plan);
            command_lines.push(AppDesktopGbaBrowseShellCommandLine {
                label: "headless-picked-files",
                command_line: build_gba_headless_bridge_command_line(&launch_plan),
            });
            None
        }
        Err(error) => Some(format!("Current picked-file headless preview unavailable: {}", error.message())),
    };

    AppDesktopGbaBrowseShellCommandPreview {
        selection_summary_lines,
        command_lines,
        preview_message,
    }
}

fn build_selection_source_summary_lines(
    selection_label: &str,
    selected_sources: &[String],
) -> Vec<String> {
    let mut selection_summary_lines = vec![format!(
        "{selection_label} spans {} GBA console{}.",
        selected_sources.len(),
        plural_suffix(selected_sources.len()),
    )];
    selection_summary_lines.extend(
        selected_sources
            .iter()
            .enumerate()
            .map(|(console_index, selected_source)| format!("Console {console_index} source: {selected_source}")),
    );

    selection_summary_lines
}

fn build_launch_plan_selection_summary_lines(
    selection_label: &str,
    launch_plan: &AppDesktopGbaLaunchPlan,
) -> Vec<String> {
    let mut selection_summary_lines = vec![format!(
        "{selection_label} spans {} GBA console{}.",
        launch_plan.console_launch_plans().len(),
        plural_suffix(launch_plan.console_launch_plans().len()),
    )];
    selection_summary_lines.extend(
        launch_plan
            .console_launch_plans()
            .iter()
            .map(|console_launch_plan| {
                format!(
                    "Console {}: {} -> {}",
                    console_launch_plan.console_index(),
                    console_launch_plan.cartridge_rom_file_path().display(),
                    console_launch_plan.cartridge_save_output_file_path().display(),
                )
            }),
    );
    selection_summary_lines.push(format!("Bitmap output: {}", launch_plan.bitmap_output_file_path().display(),));

    selection_summary_lines
}

fn plural_suffix(item_count: usize) -> &'static str {
    if item_count == 1 { "" } else { "s" }
}

fn build_active_staged_selection_command_preview(
    active_staged_selection_source: Option<AppDesktopGbaBrowseShellStagedSelectionSource>,
    working_directory: &Path,
    browse_catalog: &AppDesktopGbaBrowseCatalog,
    selected_repo_rom_file_paths: &BTreeSet<PathBuf>,
    selected_direct_rom_file_paths: &[PathBuf],
) -> Option<AppDesktopGbaBrowseShellCommandPreview> {
    match active_staged_selection_source {
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection) => Some(build_selected_repo_command_preview(
            working_directory,
            browse_catalog,
            selected_repo_rom_file_paths,
        )),
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles) => Some(build_selected_direct_rom_file_command_preview(
            working_directory,
            selected_direct_rom_file_paths,
        )),
        None => None,
    }
}

fn build_browse_shell_command_lines(last_attempted_launch_plan: Option<&AppDesktopGbaLaunchPlan>) -> Vec<AppDesktopGbaBrowseShellCommandLine> {
    let Some(last_attempted_launch_plan) = last_attempted_launch_plan else {
        return Vec::new();
    };

    vec![
        AppDesktopGbaBrowseShellCommandLine {
            label: "desktop-retry",
            command_line: build_gba_launch_plan_retry_command_line(last_attempted_launch_plan),
        },
        AppDesktopGbaBrowseShellCommandLine {
            label: "headless-launch",
            command_line: build_gba_headless_bridge_command_line(last_attempted_launch_plan),
        },
    ]
}

fn show_browse_shell_command_line(
    ui: &mut egui::Ui,
    context: &egui::Context,
    command_line: &AppDesktopGbaBrowseShellCommandLine,
    last_copied_command_label: &mut Option<&'static str>,
) {
    ui.group(|ui| {
        ui.horizontal_wrapped(|ui| {
            ui.strong(command_line.label);
            if ui.button("Copy").clicked() {
                context.copy_text(command_line.command_line.clone());
                *last_copied_command_label = Some(command_line.label);
            }
        });
        ui.monospace(&command_line.command_line);
    });
}

fn show_browse_shell_selection_summary(
    ui: &mut egui::Ui,
    selection_summary_lines: &[String],
) {
    let Some((lead_line, detail_lines)) = selection_summary_lines.split_first() else {
        return;
    };

    ui.group(|ui| {
        ui.label(lead_line);
        for detail_line in detail_lines {
            ui.monospace(detail_line);
        }
    });
}

fn build_active_command_preview_section_heading(active_staged_selection_source: AppDesktopGbaBrowseShellStagedSelectionSource) -> &'static str {
    match active_staged_selection_source {
        AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection => "Active repo selection.",
        AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles => "Active picked-file selection.",
    }
}

fn build_active_command_preview_commands_heading(active_staged_selection_source: AppDesktopGbaBrowseShellStagedSelectionSource) -> &'static str {
    match active_staged_selection_source {
        AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection => "Copy-ready commands for the active repo selection.",
        AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles => "Copy-ready commands for the active picked-file selection.",
    }
}

fn show_active_browse_shell_command_preview_section(
    ui: &mut egui::Ui,
    context: &egui::Context,
    active_staged_selection_source: Option<AppDesktopGbaBrowseShellStagedSelectionSource>,
    working_directory: &Path,
    browse_catalog: &AppDesktopGbaBrowseCatalog,
    selected_repo_rom_file_paths: &BTreeSet<PathBuf>,
    selected_direct_rom_file_paths: &[PathBuf],
    last_copied_command_label: &mut Option<&'static str>,
) -> bool {
    let Some(active_staged_selection_source) = active_staged_selection_source else {
        return false;
    };
    let Some(command_preview) = build_active_staged_selection_command_preview(
        Some(active_staged_selection_source),
        working_directory,
        browse_catalog,
        selected_repo_rom_file_paths,
        selected_direct_rom_file_paths,
    ) else {
        return false;
    };
    if command_preview.selection_summary_lines.is_empty() && command_preview.command_lines.is_empty() && command_preview.preview_message.is_none() {
        return false;
    }

    ui.label(build_active_command_preview_section_heading(active_staged_selection_source));

    if !command_preview.selection_summary_lines.is_empty() {
        show_browse_shell_selection_summary(ui, &command_preview.selection_summary_lines);
    }
    if !command_preview.command_lines.is_empty() {
        ui.label(build_active_command_preview_commands_heading(active_staged_selection_source));
        for command_line in &command_preview.command_lines {
            show_browse_shell_command_line(ui, context, command_line, last_copied_command_label);
        }
    }
    if let Some(preview_message) = &command_preview.preview_message {
        ui.small(preview_message);
    }

    true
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
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    use common_errors::DolrusError;

    use super::{
        AppDesktopGbaBrowseShellApp, AppDesktopGbaBrowseShellLaunchResult, AppDesktopGbaBrowseShellStagedSelectionSource,
        build_active_command_preview_commands_heading, build_active_command_preview_section_heading, build_active_staged_selection_command_preview,
        build_active_staged_selection_toolbar_label, build_browse_shell_command_lines, build_browse_shell_status_line, build_launch_button_label,
        build_launch_plan_selection_summary_lines, build_selected_direct_rom_file_command_preview, build_selected_repo_command_preview,
        build_selected_repo_rom_file_paths, build_selected_repo_rom_queries, build_selection_source_summary_lines, build_staged_selection_activity_lines,
        execute_gba_launch_plan_and_load_bitmap_capture_with_executor, resolve_active_staged_selection_source, retain_selected_repo_rom_file_paths_in_catalog,
        should_show_make_active_button,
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
    fn build_selected_repo_rom_queries_preserves_browse_catalog_order() {
        let browse_catalog = build_test_browse_catalog();
        let selected_repo_rom_file_paths = BTreeSet::from([
            PathBuf::from("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"),
            PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
        ]);

        let selected_repo_rom_queries = build_selected_repo_rom_queries(&browse_catalog, &selected_repo_rom_file_paths);

        assert_eq!(selected_repo_rom_queries, vec!["Golden Sun.gba", "Metroid Fusion.gba"]);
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
    fn resolve_active_staged_selection_source_prefers_the_explicit_active_source_when_both_are_staged() {
        assert_eq!(
            resolve_active_staged_selection_source(Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles), true, true,),
            Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles)
        );
    }

    #[test]
    fn resolve_active_staged_selection_source_falls_back_to_the_remaining_staged_source() {
        assert_eq!(
            resolve_active_staged_selection_source(Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection), false, true,),
            Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles)
        );
        assert_eq!(
            resolve_active_staged_selection_source(Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles), true, false,),
            Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection)
        );
    }

    #[test]
    fn build_active_staged_selection_toolbar_label_reports_none_and_each_selection_kind() {
        assert_eq!(build_active_staged_selection_toolbar_label(None), "Active staged: none");
        assert_eq!(
            build_active_staged_selection_toolbar_label(Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection)),
            "Active staged: repo selection"
        );
        assert_eq!(
            build_active_staged_selection_toolbar_label(Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles)),
            "Active staged: picked-file selection"
        );
    }

    #[test]
    fn remove_selected_direct_rom_file_path_drops_only_the_targeted_pick_and_clears_copied_preview_feedback() {
        let mut browse_shell_app = AppDesktopGbaBrowseShellApp::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
        browse_shell_app.selected_direct_rom_file_paths = vec![
            PathBuf::from("C:/Projects/Dolrus/external-roms/Golden Sun.gba"),
            PathBuf::from("C:/Projects/Dolrus/external-roms/Metroid Fusion.gba"),
        ];
        browse_shell_app.active_staged_selection_source = Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles);
        browse_shell_app.last_copied_command_label = Some("desktop-picked-files");

        browse_shell_app.remove_selected_direct_rom_file_path(Path::new("C:/Projects/Dolrus/external-roms/Golden Sun.gba"));

        assert_eq!(
            browse_shell_app.selected_direct_rom_file_paths,
            vec![PathBuf::from(
                "C:/Projects/Dolrus/external-roms/Metroid Fusion.gba"
            ),]
        );
        assert_eq!(
            browse_shell_app.active_staged_selection_source(),
            Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles)
        );
        assert_eq!(browse_shell_app.last_copied_command_label, None);
    }

    #[test]
    fn remove_selected_direct_rom_file_path_falls_back_to_repo_selection_when_no_picks_remain() {
        let mut browse_shell_app = AppDesktopGbaBrowseShellApp::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
        browse_shell_app.selected_repo_rom_file_paths = BTreeSet::from([PathBuf::from(
            "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba",
        )]);
        browse_shell_app.selected_direct_rom_file_paths = vec![PathBuf::from("C:/Projects/Dolrus/external-roms/Golden Sun.gba")];
        browse_shell_app.active_staged_selection_source = Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles);

        browse_shell_app.remove_selected_direct_rom_file_path(Path::new("C:/Projects/Dolrus/external-roms/Golden Sun.gba"));

        assert!(browse_shell_app.selected_direct_rom_file_paths.is_empty());
        assert_eq!(
            browse_shell_app.active_staged_selection_source(),
            Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection)
        );
    }

    #[test]
    fn move_selected_direct_rom_file_path_reorders_picks_and_clears_copied_preview_feedback() {
        let mut browse_shell_app = AppDesktopGbaBrowseShellApp::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
        browse_shell_app.selected_direct_rom_file_paths = vec![
            PathBuf::from("C:/Projects/Dolrus/external-roms/Golden Sun.gba"),
            PathBuf::from("C:/Projects/Dolrus/external-roms/Metroid Fusion.gba"),
            PathBuf::from("C:/Projects/Dolrus/external-roms/Mario & Luigi.gba"),
        ];
        browse_shell_app.active_staged_selection_source = Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles);
        browse_shell_app.last_copied_command_label = Some("desktop-picked-files");

        browse_shell_app.move_selected_direct_rom_file_path(2, 1);

        assert_eq!(
            browse_shell_app.selected_direct_rom_file_paths,
            vec![
                PathBuf::from("C:/Projects/Dolrus/external-roms/Golden Sun.gba"),
                PathBuf::from("C:/Projects/Dolrus/external-roms/Mario & Luigi.gba"),
                PathBuf::from("C:/Projects/Dolrus/external-roms/Metroid Fusion.gba"),
            ]
        );
        assert_eq!(
            browse_shell_app.active_staged_selection_source(),
            Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles)
        );
        assert_eq!(browse_shell_app.last_copied_command_label, None);
    }

    #[test]
    fn move_selected_direct_rom_file_path_ignores_out_of_bounds_requests() {
        let mut browse_shell_app = AppDesktopGbaBrowseShellApp::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
        browse_shell_app.selected_direct_rom_file_paths = vec![
            PathBuf::from("C:/Projects/Dolrus/external-roms/Golden Sun.gba"),
            PathBuf::from("C:/Projects/Dolrus/external-roms/Metroid Fusion.gba"),
        ];
        browse_shell_app.last_copied_command_label = Some("desktop-picked-files");

        browse_shell_app.move_selected_direct_rom_file_path(1, 3);

        assert_eq!(
            browse_shell_app.selected_direct_rom_file_paths,
            vec![
                PathBuf::from("C:/Projects/Dolrus/external-roms/Golden Sun.gba"),
                PathBuf::from("C:/Projects/Dolrus/external-roms/Metroid Fusion.gba"),
            ]
        );
        assert_eq!(browse_shell_app.last_copied_command_label, Some("desktop-picked-files"));
    }

    #[test]
    fn build_launch_button_label_marks_only_the_active_staged_source() {
        assert_eq!(
            build_launch_button_label(
                AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection,
                Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection),
            ),
            "Open Selected (Active)"
        );
        assert_eq!(
            build_launch_button_label(
                AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection,
                Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles),
            ),
            "Open Selected"
        );
        assert_eq!(
            build_launch_button_label(
                AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles,
                Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles),
            ),
            "Open Picked Files (Active)"
        );
    }

    #[test]
    fn should_show_make_active_button_only_when_both_sources_are_staged_and_this_source_is_inactive() {
        assert!(should_show_make_active_button(
            AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection,
            Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles),
            true,
            true,
        ));
        assert!(!should_show_make_active_button(
            AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles,
            Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles),
            true,
            true,
        ));
        assert!(!should_show_make_active_button(
            AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection,
            Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles),
            true,
            false,
        ));
    }

    #[test]
    fn build_staged_selection_activity_lines_focus_on_the_active_source_only() {
        assert_eq!(
            build_staged_selection_activity_lines(Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles), 1, 2,),
            vec![
                "Active staged source: picked-file selection (2 GBA consoles).".to_owned(),
                "Use 'Open Picked Files (Active)' to launch the active picked-file selection.".to_owned(),
            ]
        );
        assert_eq!(
            build_staged_selection_activity_lines(None, 0, 0),
            vec![
                "No GBA selection is currently staged for launch.".to_owned(),
                "Select repo ROMs or pick ROM files to prepare a launch.".to_owned(),
            ]
        );
    }

    #[test]
    fn active_command_preview_headings_match_the_active_source_only() {
        assert_eq!(
            build_active_command_preview_section_heading(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection),
            "Active repo selection."
        );
        assert_eq!(
            build_active_command_preview_commands_heading(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles),
            "Copy-ready commands for the active picked-file selection."
        );
    }

    #[test]
    fn build_active_staged_selection_command_preview_returns_only_the_active_source_preview() {
        let browse_catalog = build_test_browse_catalog();
        let selected_repo_rom_file_paths = BTreeSet::from([PathBuf::from(
            "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba",
        )]);
        let selected_direct_rom_file_paths = vec![PathBuf::from("C:/Projects/Dolrus/external-roms/Golden Sun.gba")];
        let active_command_preview = build_active_staged_selection_command_preview(
            Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles),
            Path::new("C:/Projects/Dolrus/dolrus"),
            &browse_catalog,
            &selected_repo_rom_file_paths,
            &selected_direct_rom_file_paths,
        )
        .unwrap();

        assert_eq!(
            active_command_preview.selection_summary_lines[0],
            "Current picked-file selection spans 1 GBA console."
        );
        assert!(active_command_preview.selection_summary_lines[1].contains("C:/Projects/Dolrus/external-roms/Golden Sun.gba"));
        assert_eq!(active_command_preview.command_lines.len(), 2);
        assert_eq!(active_command_preview.command_lines[0].label, "desktop-picked-files");
        assert_eq!(active_command_preview.command_lines[1].label, "headless-picked-files");
    }

    #[test]
    fn build_selected_repo_command_preview_returns_desktop_and_headless_commands_for_the_current_selection() {
        let temporary_repository_root = create_temporary_repository_layout("selection-command-preview");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let first_rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
        let second_rom_file_path = gba_game_library_directory.join("Metroid Fusion.gba");

        fs::write(&first_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
        fs::write(&second_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let browse_catalog = build_test_browse_catalog_from_paths(&first_rom_file_path, &second_rom_file_path);
        let selected_repo_rom_file_paths = BTreeSet::from([second_rom_file_path.clone(), first_rom_file_path.clone()]);

        let command_preview = build_selected_repo_command_preview(&nested_working_directory, &browse_catalog, &selected_repo_rom_file_paths);

        assert_eq!(
            command_preview.selection_summary_lines,
            vec![
                "Current repo selection spans 2 GBA consoles.".to_owned(),
                format!(
                    "Console 0: {} -> {}",
                    first_rom_file_path.display(),
                    first_rom_file_path.with_extension("sav").display()
                ),
                format!(
                    "Console 1: {} -> {}",
                    second_rom_file_path.display(),
                    second_rom_file_path.with_extension("sav").display()
                ),
                format!(
                    "Bitmap output: {}",
                    temporary_repository_root
                        .join("captures")
                        .join("app-desktop-gba-session.bmp")
                        .display()
                ),
            ]
        );
        assert_eq!(command_preview.command_lines.len(), 2);
        assert_eq!(command_preview.command_lines[0].label, "desktop-selection");
        assert_eq!(
            command_preview.command_lines[0].command_line,
            "cargo run -q -p app-desktop -- --open-game-library-gba-rom \"Golden Sun.gba\" --open-game-library-gba-rom \"Metroid Fusion.gba\""
        );
        assert_eq!(command_preview.command_lines[1].label, "headless-selection");
        assert!(
            command_preview.command_lines[1]
                .command_line
                .contains("cargo run -q -p app-headless -- gba-linked-run --gba-count 2")
        );
        assert!(command_preview.preview_message.is_none());

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn build_selected_repo_command_preview_reports_headless_preview_failures_without_hiding_the_desktop_command() {
        let browse_catalog = build_test_browse_catalog();
        let selected_repo_rom_file_paths = BTreeSet::from([PathBuf::from(
            "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba",
        )]);
        let isolated_working_directory = std::env::temp_dir().join("dolrus-app-desktop-selection-preview-missing-root");

        let command_preview = build_selected_repo_command_preview(&isolated_working_directory, &browse_catalog, &selected_repo_rom_file_paths);

        assert_eq!(
            command_preview.selection_summary_lines,
            vec![
                "Current repo selection spans 1 GBA console.".to_owned(),
                "Console 0 source: Golden Sun.gba".to_owned(),
            ]
        );
        assert_eq!(command_preview.command_lines.len(), 1);
        assert_eq!(command_preview.command_lines[0].label, "desktop-selection");
        assert_eq!(
            command_preview.command_lines[0].command_line,
            "cargo run -q -p app-desktop -- --open-game-library-gba-rom \"Golden Sun.gba\""
        );
        assert_eq!(
            command_preview.preview_message,
            Some(format!(
                "Current selection headless preview unavailable: app-headless could not find the repo root while resolving --open-gba-rom-file from '{}'",
                isolated_working_directory.display()
            ),)
        );
    }

    #[test]
    fn build_selected_direct_rom_file_command_preview_returns_desktop_and_headless_commands_for_picked_files() {
        let temporary_repository_root = create_temporary_repository_layout("direct-command-preview");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let external_rom_directory = temporary_repository_root.join("external-roms");
        let first_rom_file_path = external_rom_directory.join("Golden Sun.gba");
        let second_rom_file_path = external_rom_directory.join("Mario & Luigi.gba");

        fs::create_dir_all(&external_rom_directory).unwrap();
        fs::write(&first_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
        fs::write(&second_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let command_preview =
            build_selected_direct_rom_file_command_preview(&nested_working_directory, &[first_rom_file_path.clone(), second_rom_file_path.clone()]);

        assert_eq!(
            command_preview.selection_summary_lines,
            vec![
                "Current picked-file selection spans 2 GBA consoles.".to_owned(),
                format!(
                    "Console 0: {} -> {}",
                    first_rom_file_path.display(),
                    first_rom_file_path.with_extension("sav").display()
                ),
                format!(
                    "Console 1: {} -> {}",
                    second_rom_file_path.display(),
                    second_rom_file_path.with_extension("sav").display()
                ),
                format!(
                    "Bitmap output: {}",
                    temporary_repository_root
                        .join("captures")
                        .join("app-desktop-gba-session.bmp")
                        .display()
                ),
            ]
        );
        assert_eq!(command_preview.command_lines.len(), 2);
        assert_eq!(command_preview.command_lines[0].label, "desktop-picked-files");
        assert_eq!(
            command_preview.command_lines[0].command_line,
            format!(
                "cargo run -q -p app-desktop -- --open-gba-rom-file \"{}\" --open-gba-rom-file \"{}\"",
                first_rom_file_path.display(),
                second_rom_file_path.display()
            )
        );
        assert_eq!(command_preview.command_lines[1].label, "headless-picked-files");
        assert!(
            command_preview.command_lines[1]
                .command_line
                .contains("cargo run -q -p app-headless -- gba-linked-run --gba-count 2")
        );
        assert!(command_preview.preview_message.is_none());

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn build_selected_direct_rom_file_command_preview_reports_headless_preview_failures_without_hiding_the_desktop_command() {
        let selected_direct_rom_file_paths = vec![PathBuf::from("C:/Projects/Dolrus/external-roms/Golden Sun.gba")];
        let isolated_working_directory = std::env::temp_dir().join("dolrus-app-desktop-direct-preview-missing-root");

        let command_preview = build_selected_direct_rom_file_command_preview(&isolated_working_directory, &selected_direct_rom_file_paths);

        assert_eq!(
            command_preview.selection_summary_lines,
            vec![
                "Current picked-file selection spans 1 GBA console.".to_owned(),
                "Console 0 source: C:/Projects/Dolrus/external-roms/Golden Sun.gba".to_owned(),
            ]
        );
        assert_eq!(command_preview.command_lines.len(), 1);
        assert_eq!(command_preview.command_lines[0].label, "desktop-picked-files");
        assert_eq!(
            command_preview.command_lines[0].command_line,
            "cargo run -q -p app-desktop -- --open-gba-rom-file \"C:/Projects/Dolrus/external-roms/Golden Sun.gba\""
        );
        assert_eq!(
            command_preview.preview_message,
            Some(format!(
                "Current picked-file headless preview unavailable: app-headless could not find the repo root while resolving --open-gba-rom-file from '{}'",
                isolated_working_directory.display()
            ),)
        );
    }

    #[test]
    fn build_browse_shell_command_lines_return_retry_and_headless_commands_for_the_last_attempt() {
        let command_lines = build_browse_shell_command_lines(Some(&build_test_launch_plan()));

        assert_eq!(command_lines.len(), 2);
        assert_eq!(command_lines[0].label, "desktop-retry");
        assert!(command_lines[0].command_line.contains("--open-gba-rom-file"));
        assert!(command_lines[0].command_line.contains("--render-bitmap-file"));
        assert_eq!(command_lines[1].label, "headless-launch");
        assert!(
            command_lines[1]
                .command_line
                .contains("cargo run -q -p app-headless -- gba-linked-run")
        );
    }

    #[test]
    fn build_browse_shell_command_lines_return_no_commands_without_a_launch_attempt() {
        assert!(build_browse_shell_command_lines(None).is_empty());
    }

    #[test]
    fn build_selection_source_summary_lines_use_console_ordered_source_entries() {
        let selection_summary_lines =
            build_selection_source_summary_lines("Current repo selection", &["Golden Sun.gba".to_owned(), "Metroid Fusion.gba".to_owned()]);

        assert_eq!(
            selection_summary_lines,
            vec![
                "Current repo selection spans 2 GBA consoles.".to_owned(),
                "Console 0 source: Golden Sun.gba".to_owned(),
                "Console 1 source: Metroid Fusion.gba".to_owned(),
            ]
        );
    }

    #[test]
    fn build_launch_plan_selection_summary_lines_include_save_and_bitmap_outputs() {
        let selection_summary_lines = build_launch_plan_selection_summary_lines("Current picked-file selection", &build_test_launch_plan());

        assert_eq!(
            selection_summary_lines,
            vec![
                "Current picked-file selection spans 2 GBA consoles.".to_owned(),
                "Console 0: C:/Projects/Dolrus/game_library/gba/Golden Sun.gba -> C:/Projects/Dolrus/game_library/gba/Golden Sun.sav".to_owned(),
                "Console 1: C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba -> C:/Projects/Dolrus/game_library/gba/Metroid Fusion.sav".to_owned(),
                "Bitmap output: C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp".to_owned(),
            ]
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
        build_test_browse_catalog_from_paths(
            Path::new("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
            Path::new("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"),
        )
    }

    fn build_test_browse_catalog_from_paths(
        first_rom_file_path: &Path,
        second_rom_file_path: &Path,
    ) -> AppDesktopGbaBrowseCatalog {
        AppDesktopGbaBrowseCatalog {
            rom_entries: vec![
                AppDesktopGbaBrowseEntry {
                    cartridge_rom_file_name: "Golden Sun.gba".to_owned(),
                    cartridge_rom_file_path: first_rom_file_path.to_path_buf(),
                    cartridge_save_file_path: first_rom_file_path.with_extension("sav"),
                    cartridge_save_file_exists: false,
                },
                AppDesktopGbaBrowseEntry {
                    cartridge_rom_file_name: "Metroid Fusion.gba".to_owned(),
                    cartridge_rom_file_path: second_rom_file_path.to_path_buf(),
                    cartridge_save_file_path: second_rom_file_path.with_extension("sav"),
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
