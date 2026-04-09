mod app_desktop_gba_browse_shell_command_preview;
mod app_desktop_gba_browse_shell_launch_execution;
mod app_desktop_gba_browse_shell_persistence;
mod app_desktop_gba_browse_shell_selection_state;
#[cfg(test)]
mod app_desktop_gba_browse_shell_tests;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use common_errors::DolrusError;
use eframe::egui::{self, ColorImage, RichText, TextureHandle, Vec2};
use platform_file_dialog::pick_gba_rom_file_paths;

use self::app_desktop_gba_browse_shell_command_preview::{
    build_browse_shell_command_lines, show_active_browse_shell_command_preview_section, show_browse_shell_command_line, show_browse_shell_selection_summary,
};
use self::app_desktop_gba_browse_shell_launch_execution::{AppDesktopGbaBrowseShellLaunchResult, execute_gba_launch_plan_and_load_bitmap_capture};
use self::app_desktop_gba_browse_shell_persistence::{
    AppDesktopGbaBrowseShellPersistedFailedLaunchRecord, AppDesktopGbaBrowseShellPersistedLaunchRecord, AppDesktopGbaBrowseShellPersistedState,
    build_browse_shell_state_file_path, load_persisted_browse_shell_state, save_persisted_browse_shell_state,
};
use self::app_desktop_gba_browse_shell_selection_state::{
    AppDesktopGbaBrowseShellStagedSelectionSource, build_active_staged_selection_rom_file_paths, build_browse_shell_status_line, build_launch_button_label,
    plural_suffix, resolve_active_staged_selection_source, retain_existing_direct_rom_file_paths, retain_selected_repo_rom_file_paths_in_catalog,
    should_show_make_active_button,
};
use crate::{
    AppDesktopGbaBrowseCatalog, AppDesktopGbaLaunchPlan, build_gba_open_launch_plan, load_gba_bitmap_capture_from_file, load_gba_game_library_browse_catalog,
};

const BROWSE_SHELL_WINDOW_TITLE: &str = "Dolrus Desktop";
const BROWSE_SHELL_DEFAULT_VIEWPORT_SIZE: [f32; 2] = [1280.0, 900.0];
const BROWSE_SHELL_MIN_VIEWPORT_SIZE: [f32; 2] = [960.0, 720.0];
const INCOMPLETE_LAUNCH_RESTORE_MESSAGE: &str = "The last GBA launch did not finish before the native browse shell closed. Retry the launch to continue.";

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

struct AppDesktopGbaBrowseShellApp {
    working_directory: PathBuf,
    browse_shell_state_file_path: Option<PathBuf>,
    browse_catalog: AppDesktopGbaBrowseCatalog,
    selected_repo_rom_file_paths: Vec<PathBuf>,
    selected_direct_rom_file_paths: Vec<PathBuf>,
    active_staged_selection_source: Option<AppDesktopGbaBrowseShellStagedSelectionSource>,
    last_attempted_launch_plan: Option<AppDesktopGbaLaunchPlan>,
    last_incomplete_launch_plan: Option<AppDesktopGbaLaunchPlan>,
    last_launch_result: Option<AppDesktopGbaBrowseShellLaunchResult>,
    last_failed_launch_record: Option<AppDesktopGbaBrowseShellPersistedFailedLaunchRecord>,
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
        let browse_shell_state_file_path = build_browse_shell_state_file_path(&working_directory);
        let mut browse_shell_app = Self {
            working_directory,
            browse_shell_state_file_path,
            browse_catalog,
            selected_repo_rom_file_paths: Vec::new(),
            selected_direct_rom_file_paths: Vec::new(),
            active_staged_selection_source: None,
            last_attempted_launch_plan: None,
            last_incomplete_launch_plan: None,
            last_launch_result: None,
            last_failed_launch_record: None,
            last_error_message: None,
            last_copied_command_label: None,
            pending_launch_receiver: None,
            texture: None,
        };
        if let Some(state_file_path) = browse_shell_app.browse_shell_state_file_path.clone() {
            match load_persisted_browse_shell_state(&state_file_path) {
                Ok(Some(persisted_state)) => {
                    browse_shell_app.apply_persisted_state(persisted_state);
                    if let Err(error) = browse_shell_app.persist_current_state() {
                        browse_shell_app.last_error_message = Some(error.message().to_owned());
                    }
                }
                Ok(None) => {}
                Err(error) => browse_shell_app.last_error_message = Some(error.message().to_owned()),
            }
        }

        browse_shell_app
    }

    fn apply_persisted_state(
        &mut self,
        persisted_state: AppDesktopGbaBrowseShellPersistedState,
    ) {
        self.selected_repo_rom_file_paths = persisted_state.selected_repo_rom_file_paths;
        retain_selected_repo_rom_file_paths_in_catalog(&mut self.selected_repo_rom_file_paths, &self.browse_catalog);
        self.selected_direct_rom_file_paths = persisted_state.selected_direct_rom_file_paths;
        retain_existing_direct_rom_file_paths(&mut self.selected_direct_rom_file_paths);
        self.active_staged_selection_source = resolve_active_staged_selection_source(
            persisted_state.active_staged_selection_source,
            !self.selected_repo_rom_file_paths.is_empty(),
            !self.selected_direct_rom_file_paths.is_empty(),
        );
        if let Some(last_successful_launch_record) = persisted_state.last_successful_launch_record {
            self.restore_last_successful_launch_record(last_successful_launch_record);
        }
        if let Some(last_failed_launch_record) = persisted_state.last_failed_launch_record {
            self.restore_last_failed_launch_record(last_failed_launch_record);
        }
        if let Some(last_incomplete_launch_plan) = persisted_state.last_incomplete_launch_plan {
            self.restore_last_incomplete_launch_plan(last_incomplete_launch_plan);
        }
    }

    fn build_persisted_state(&self) -> AppDesktopGbaBrowseShellPersistedState {
        AppDesktopGbaBrowseShellPersistedState {
            selected_repo_rom_file_paths: self.selected_repo_rom_file_paths.clone(),
            selected_direct_rom_file_paths: self.selected_direct_rom_file_paths.clone(),
            active_staged_selection_source: self.active_staged_selection_source(),
            last_incomplete_launch_plan: self.last_incomplete_launch_plan.clone(),
            last_successful_launch_record: self
                .last_launch_result
                .as_ref()
                .map(|last_launch_result| AppDesktopGbaBrowseShellPersistedLaunchRecord {
                    launch_plan: last_launch_result.launch_plan.clone(),
                    headless_output: last_launch_result.headless_output.clone(),
                }),
            last_failed_launch_record: self.last_failed_launch_record.clone(),
        }
    }

    fn restore_last_successful_launch_record(
        &mut self,
        last_successful_launch_record: AppDesktopGbaBrowseShellPersistedLaunchRecord,
    ) {
        self.last_attempted_launch_plan = Some(last_successful_launch_record.launch_plan.clone());
        match load_gba_bitmap_capture_from_file(
            last_successful_launch_record
                .launch_plan
                .bitmap_output_file_path(),
        ) {
            Ok(bitmap_capture) => {
                self.last_error_message = None;
                self.last_launch_result = Some(AppDesktopGbaBrowseShellLaunchResult {
                    launch_plan: last_successful_launch_record.launch_plan,
                    headless_output: last_successful_launch_record.headless_output,
                    bitmap_capture,
                });
            }
            Err(error) => {
                self.last_launch_result = None;
                self.last_error_message = Some(format!(
                    "app-desktop could not restore the last successful GBA bitmap capture: {}",
                    error.message()
                ));
            }
        }
    }

    fn restore_last_failed_launch_record(
        &mut self,
        last_failed_launch_record: AppDesktopGbaBrowseShellPersistedFailedLaunchRecord,
    ) {
        self.last_attempted_launch_plan = Some(last_failed_launch_record.launch_plan.clone());
        self.last_error_message = Some(last_failed_launch_record.error_message.clone());
        self.last_failed_launch_record = Some(last_failed_launch_record);
    }

    fn restore_last_incomplete_launch_plan(
        &mut self,
        last_incomplete_launch_plan: AppDesktopGbaLaunchPlan,
    ) {
        self.last_attempted_launch_plan = Some(last_incomplete_launch_plan.clone());
        self.last_incomplete_launch_plan = Some(last_incomplete_launch_plan);
        self.last_failed_launch_record = None;
        self.last_error_message = Some(INCOMPLETE_LAUNCH_RESTORE_MESSAGE.to_owned());
    }

    fn persist_current_state(&self) -> Result<(), DolrusError> {
        let Some(state_file_path) = self.browse_shell_state_file_path.as_deref() else {
            return Ok(());
        };

        save_persisted_browse_shell_state(state_file_path, &self.build_persisted_state())
    }

    fn persist_current_state_or_record_error(&mut self) {
        if let Err(error) = self.persist_current_state() {
            self.last_error_message = Some(error.message().to_owned());
        }
    }

    fn refresh_browse_catalog(&mut self) -> Result<(), DolrusError> {
        self.browse_catalog = load_gba_game_library_browse_catalog(&self.working_directory)?;
        retain_selected_repo_rom_file_paths_in_catalog(&mut self.selected_repo_rom_file_paths, &self.browse_catalog);
        self.refresh_active_staged_selection_source();
        self.persist_current_state_or_record_error();
        Ok(())
    }

    fn launch_selected_repo_roms(&mut self) {
        let selected_rom_file_paths = self.selected_repo_rom_file_paths.clone();
        if selected_rom_file_paths.is_empty() {
            self.last_error_message = Some("Select at least one repo GBA ROM before launching.".to_owned());
            return;
        }

        self.set_active_staged_selection_source(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection);
        self.start_launch_for_selected_rom_file_paths(selected_rom_file_paths);
    }

    fn add_selected_repo_rom_file_path(
        &mut self,
        selected_rom_file_path: &Path,
    ) {
        if self
            .selected_repo_rom_file_paths
            .iter()
            .any(|existing_rom_file_path| existing_rom_file_path == selected_rom_file_path)
        {
            return;
        }

        self.selected_repo_rom_file_paths
            .push(selected_rom_file_path.to_path_buf());
        self.set_active_staged_selection_source(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection);
        self.last_error_message = None;
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    fn remove_selected_repo_rom_file_path(
        &mut self,
        removed_rom_file_path: &Path,
    ) {
        self.selected_repo_rom_file_paths
            .retain(|selected_rom_file_path| selected_rom_file_path != removed_rom_file_path);
        self.refresh_active_staged_selection_source();
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    fn move_selected_repo_rom_file_path(
        &mut self,
        source_console_index: usize,
        destination_console_index: usize,
    ) {
        if source_console_index >= self.selected_repo_rom_file_paths.len()
            || destination_console_index >= self.selected_repo_rom_file_paths.len()
            || source_console_index == destination_console_index
        {
            return;
        }

        let moved_rom_file_path = self.selected_repo_rom_file_paths.remove(source_console_index);
        self.selected_repo_rom_file_paths
            .insert(destination_console_index, moved_rom_file_path);
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    fn pick_direct_rom_file_selection(&mut self) {
        match pick_gba_rom_file_paths(&self.working_directory) {
            Ok(Some(selected_rom_file_paths)) => {
                self.selected_direct_rom_file_paths = selected_rom_file_paths;
                self.set_active_staged_selection_source(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles);
                self.last_error_message = None;
                self.last_copied_command_label = None;
                self.persist_current_state_or_record_error();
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

    fn launch_active_staged_selection(&mut self) {
        let active_staged_selection_source = self.active_staged_selection_source();
        let Some(selected_rom_file_paths) = build_active_staged_selection_rom_file_paths(
            active_staged_selection_source,
            &self.selected_repo_rom_file_paths,
            &self.selected_direct_rom_file_paths,
        ) else {
            self.last_error_message = Some("Stage repo ROMs or pick ROM files before launching the active selection.".to_owned());
            return;
        };

        let Some(active_staged_selection_source) = active_staged_selection_source else {
            self.last_error_message = Some("Stage repo ROMs or pick ROM files before launching the active selection.".to_owned());
            return;
        };

        self.set_active_staged_selection_source(active_staged_selection_source);
        self.start_launch_for_selected_rom_file_paths(selected_rom_file_paths);
    }

    fn remove_selected_direct_rom_file_path(
        &mut self,
        removed_rom_file_path: &Path,
    ) {
        self.selected_direct_rom_file_paths
            .retain(|selected_rom_file_path| selected_rom_file_path != removed_rom_file_path);
        self.refresh_active_staged_selection_source();
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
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
        self.persist_current_state_or_record_error();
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
        self.last_incomplete_launch_plan = Some(launch_plan.clone());
        self.last_failed_launch_record = None;
        self.last_error_message = None;
        self.last_copied_command_label = None;

        let working_directory = self.working_directory.clone();
        let (launch_result_sender, launch_result_receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let launch_result = execute_gba_launch_plan_and_load_bitmap_capture(&working_directory, launch_plan);
            let _ = launch_result_sender.send(launch_result);
        });
        self.pending_launch_receiver = Some(launch_result_receiver);
        self.persist_current_state_or_record_error();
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
                self.last_incomplete_launch_plan = None;
                self.last_failed_launch_record = None;
                self.last_error_message = None;
                self.last_launch_result = Some(launch_result);
                self.pending_launch_receiver = None;
                self.texture = None;
                self.persist_current_state_or_record_error();
                context.request_repaint();
            }
            Ok(Err(error)) => {
                self.pending_launch_receiver = None;
                self.record_failed_launch_attempt(error.message().to_owned());
                context.request_repaint();
            }
            Err(TryRecvError::Empty) => {
                context.request_repaint_after(Duration::from_millis(50));
            }
            Err(TryRecvError::Disconnected) => {
                self.pending_launch_receiver = None;
                self.record_failed_launch_attempt("The native browse shell lost its background GBA launch worker.".to_owned());
                context.request_repaint();
            }
        }
    }

    fn record_failed_launch_attempt(
        &mut self,
        error_message: String,
    ) {
        self.last_incomplete_launch_plan = None;
        self.last_failed_launch_record = self
            .last_attempted_launch_plan
            .clone()
            .map(|launch_plan| AppDesktopGbaBrowseShellPersistedFailedLaunchRecord {
                launch_plan,
                error_message: error_message.clone(),
            });
        self.last_error_message = Some(error_message);
        self.persist_current_state_or_record_error();
    }

    fn status_line(&self) -> String {
        build_browse_shell_status_line(
            self.pending_launch_receiver.is_some(),
            self.last_launch_result.as_ref(),
            self.last_error_message.as_deref(),
        )
    }

    fn active_staged_selection_toolbar_label(active_staged_selection_source: Option<AppDesktopGbaBrowseShellStagedSelectionSource>) -> &'static str {
        match active_staged_selection_source {
            Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection) => "Active staged: repo selection",
            Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles) => "Active staged: picked-file selection",
            None => "Active staged: none",
        }
    }

    fn open_active_staged_selection_button_label(active_staged_selection_source: Option<AppDesktopGbaBrowseShellStagedSelectionSource>) -> &'static str {
        match active_staged_selection_source {
            Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection) => "Open Active Repo Selection",
            Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles) => "Open Active Picked Files",
            None => "Open Active Selection",
        }
    }

    fn active_staged_selection_summary_line(
        &self,
        active_staged_selection_source: Option<AppDesktopGbaBrowseShellStagedSelectionSource>,
    ) -> String {
        match active_staged_selection_source {
            Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection) => format!(
                "Active launch target: repo selection in its current console order ({} GBA console{}).",
                self.selected_repo_rom_file_paths.len(),
                plural_suffix(self.selected_repo_rom_file_paths.len()),
            ),
            Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles) => format!(
                "Active launch target: picked-file selection in its current console order ({} GBA console{}).",
                self.selected_direct_rom_file_paths.len(),
                plural_suffix(self.selected_direct_rom_file_paths.len()),
            ),
            None => "Stage repo ROMs or picked files to enable one-click active launch.".to_owned(),
        }
    }

    fn staged_selection_activity_lines(
        &self,
        active_staged_selection_source: Option<AppDesktopGbaBrowseShellStagedSelectionSource>,
    ) -> Vec<String> {
        match active_staged_selection_source {
            Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection) => vec![
                format!(
                    "Active staged source: repo selection ({} GBA console{}).",
                    self.selected_repo_rom_file_paths.len(),
                    plural_suffix(self.selected_repo_rom_file_paths.len()),
                ),
                format!(
                    "Use '{}' to launch the active repo selection.",
                    build_launch_button_label(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection, active_staged_selection_source)
                ),
            ],
            Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles) => vec![
                format!(
                    "Active staged source: picked-file selection ({} GBA console{}).",
                    self.selected_direct_rom_file_paths.len(),
                    plural_suffix(self.selected_direct_rom_file_paths.len()),
                ),
                format!(
                    "Use '{}' to launch the active picked-file selection.",
                    build_launch_button_label(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles, active_staged_selection_source)
                ),
            ],
            None => vec![
                "No GBA selection is currently staged for launch.".to_owned(),
                "Select repo ROMs or pick ROM files to prepare a launch.".to_owned(),
            ],
        }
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

    fn make_staged_selection_source_active(
        &mut self,
        staged_selection_source: AppDesktopGbaBrowseShellStagedSelectionSource,
    ) {
        self.set_active_staged_selection_source(staged_selection_source);
        self.persist_current_state_or_record_error();
    }

    fn clear_selected_repo_roms(&mut self) {
        self.selected_repo_rom_file_paths.clear();
        self.refresh_active_staged_selection_source();
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    fn clear_selected_direct_rom_files(&mut self) {
        self.selected_direct_rom_file_paths.clear();
        self.refresh_active_staged_selection_source();
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    fn select_all_repo_roms(&mut self) {
        self.selected_repo_rom_file_paths = self
            .browse_catalog
            .rom_entries()
            .iter()
            .map(|browse_entry| browse_entry.cartridge_rom_file_path().to_path_buf())
            .collect();
        self.set_active_staged_selection_source(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection);
        self.last_error_message = None;
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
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
                ui.label(Self::active_staged_selection_toolbar_label(active_staged_selection_source));
            });

            ui.horizontal_wrapped(|ui| {
                let launch_in_progress = self.pending_launch_receiver.is_some();
                let active_selection_is_staged = active_staged_selection_source.is_some();

                if ui
                    .add_enabled(
                        !launch_in_progress && active_selection_is_staged,
                        egui::Button::new(Self::open_active_staged_selection_button_label(active_staged_selection_source)),
                    )
                    .clicked()
                {
                    self.launch_active_staged_selection();
                }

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
                    self.clear_selected_repo_roms();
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
                    self.make_staged_selection_source_active(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection);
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
                    self.clear_selected_direct_rom_files();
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
                    self.make_staged_selection_source_active(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles);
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

            ui.small(self.active_staged_selection_summary_line(active_staged_selection_source));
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
                                        self.add_selected_repo_rom_file_path(&rom_file_path);
                                    } else {
                                        self.remove_selected_repo_rom_file_path(&rom_file_path);
                                    }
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
                ui.heading("Selected Repo Launch Order");
                ui.small("Selected repo ROMs launch in the order shown here. Adjust this list to control console assignment.");

                if self.selected_repo_rom_file_paths.is_empty() {
                    ui.label("No repo GBA ROMs are currently selected.");
                } else {
                    let selected_repo_rom_file_paths = self.selected_repo_rom_file_paths.clone();
                    let mut removed_repo_rom_file_path = None;
                    let mut moved_repo_rom_file = None;

                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for (console_index, rom_file_path) in selected_repo_rom_file_paths.iter().enumerate() {
                            let browse_entry = self
                                .browse_catalog
                                .rom_entries()
                                .iter()
                                .find(|browse_entry| browse_entry.cartridge_rom_file_path() == rom_file_path.as_path());

                            ui.group(|ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.strong(format!("Console {console_index}"));
                                    if ui
                                        .add_enabled(console_index > 0, egui::Button::new("Move Up"))
                                        .clicked()
                                    {
                                        moved_repo_rom_file = Some((console_index, console_index - 1));
                                    }
                                    if ui
                                        .add_enabled(console_index + 1 < selected_repo_rom_file_paths.len(), egui::Button::new("Move Down"))
                                        .clicked()
                                    {
                                        moved_repo_rom_file = Some((console_index, console_index + 1));
                                    }
                                    if ui.small_button("Remove").clicked() {
                                        removed_repo_rom_file_path = Some(rom_file_path.clone());
                                    }
                                });

                                if let Some(browse_entry) = browse_entry {
                                    let save_status = if browse_entry.cartridge_save_file_exists() { "present" } else { "missing" };
                                    ui.label(browse_entry.cartridge_rom_file_name());
                                    ui.small(format!("Save: {save_status}"));
                                    ui.monospace(browse_entry.cartridge_rom_file_path().display().to_string());
                                    ui.monospace(browse_entry.cartridge_save_file_path().display().to_string());
                                } else {
                                    ui.monospace(rom_file_path.display().to_string());
                                }
                            });
                        }
                    });

                    if let Some(removed_repo_rom_file_path) = removed_repo_rom_file_path {
                        self.remove_selected_repo_rom_file_path(&removed_repo_rom_file_path);
                    }
                    if let Some((source_console_index, destination_console_index)) = moved_repo_rom_file {
                        self.move_selected_repo_rom_file_path(source_console_index, destination_console_index);
                    }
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

                show_browse_shell_selection_summary(ui, &self.staged_selection_activity_lines(active_staged_selection_source));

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
