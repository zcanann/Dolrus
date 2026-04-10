#[path = "app_desktop_main_window/app_desktop_main_window_command_preview.rs"]
mod app_desktop_main_window_command_preview;
#[path = "app_desktop_main_window/app_desktop_main_window_launch_execution.rs"]
mod app_desktop_main_window_launch_execution;
#[path = "app_desktop_main_window/app_desktop_main_window_persistence.rs"]
mod app_desktop_main_window_persistence;
#[path = "app_desktop_main_window/app_desktop_main_window_selection_state.rs"]
mod app_desktop_main_window_selection_state;
#[cfg(test)]
#[path = "app_desktop_main_window/app_desktop_main_window_tests.rs"]
mod app_desktop_main_window_tests;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use common_errors::DolrusError;
use eframe::egui::{self, Color32, ColorImage, CornerRadius, Frame, Id, Margin, Rect, Response, RichText, Sense, Stroke, TextureHandle, Vec2, pos2};
use platform_file_dialog::pick_gba_rom_file_paths;

use self::app_desktop_main_window_command_preview::{
    build_main_window_command_lines, show_active_main_window_command_preview_section, show_main_window_command_line, show_main_window_selection_summary,
};
use self::app_desktop_main_window_launch_execution::{AppDesktopMainWindowLaunchResult, execute_gba_launch_plan_and_load_bitmap_capture};
use self::app_desktop_main_window_persistence::{
    AppDesktopMainWindowPersistedLaunchRecord, AppDesktopMainWindowPersistedState, build_main_window_state_file_path, load_persisted_main_window_state,
    save_persisted_main_window_state,
};
use self::app_desktop_main_window_selection_state::{
    AppDesktopMainWindowStagedSelectionSource, build_active_staged_selection_rom_file_paths, build_launch_button_label, build_main_window_status_line,
    plural_suffix, resolve_active_staged_selection_source, retain_existing_direct_rom_file_paths, retain_selected_repo_rom_file_paths_in_catalog,
    should_show_make_active_button,
};
use crate::{
    AppDesktopGbaBrowseCatalog, AppDesktopGbaLaunchPlan, build_gba_open_launch_plan, load_gba_bitmap_capture_from_file, load_gba_game_library_browse_catalog,
};

const MAIN_WINDOW_TITLE_BAR_HEIGHT: f32 = 34.0;
const MAIN_WINDOW_TOOLBAR_HEIGHT: f32 = 114.0;
const MAIN_WINDOW_FOOTER_HEIGHT: f32 = 24.0;

#[derive(Clone, Copy, Eq, PartialEq)]
enum AppDesktopMainWindowLeftDockTab {
    GameLibrary,
    StagedSessions,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum AppDesktopMainWindowBottomDockTab {
    LaunchPlan,
    LaunchOutput,
}

#[derive(Clone, Copy)]
struct AppDesktopWorkspaceTheme {
    border_blue: Color32,
    background_primary: Color32,
    background_panel: Color32,
    background_control: Color32,
    foreground: Color32,
    foreground_preview: Color32,
    selected_background: Color32,
    selected_border: Color32,
    danger: Color32,
}

impl Default for AppDesktopWorkspaceTheme {
    fn default() -> Self {
        Self {
            border_blue: Color32::from_rgb(0x00, 0x7A, 0xCC),
            background_primary: Color32::from_rgb(0x33, 0x33, 0x33),
            background_panel: Color32::from_rgb(0x27, 0x27, 0x27),
            background_control: Color32::from_rgb(0x44, 0x44, 0x44),
            foreground: Color32::WHITE,
            foreground_preview: Color32::from_rgb(0xAF, 0xAF, 0xAF),
            selected_background: Color32::from_rgba_unmultiplied(0x26, 0xA0, 0xDA, 0x3D),
            selected_border: Color32::from_rgb(0x26, 0xA0, 0xDA),
            danger: Color32::from_rgb(0xE7, 0x20, 0x20),
        }
    }
}

pub(crate) struct AppDesktopMainWindowState {
    working_directory: PathBuf,
    main_window_state_file_path: Option<PathBuf>,
    browse_catalog: AppDesktopGbaBrowseCatalog,
    selected_repo_rom_file_paths: Vec<PathBuf>,
    selected_direct_rom_file_paths: Vec<PathBuf>,
    active_staged_selection_source: Option<AppDesktopMainWindowStagedSelectionSource>,
    last_attempted_launch_plan: Option<AppDesktopGbaLaunchPlan>,
    last_launch_result: Option<AppDesktopMainWindowLaunchResult>,
    last_error_message: Option<String>,
    last_copied_command_label: Option<&'static str>,
    pending_launch_receiver: Option<Receiver<Result<AppDesktopMainWindowLaunchResult, DolrusError>>>,
    texture: Option<TextureHandle>,
    active_left_dock_tab: AppDesktopMainWindowLeftDockTab,
    active_bottom_dock_tab: AppDesktopMainWindowBottomDockTab,
}

impl AppDesktopMainWindowState {
    pub(crate) fn new(
        working_directory: PathBuf,
        browse_catalog: AppDesktopGbaBrowseCatalog,
    ) -> Self {
        let main_window_state_file_path = build_main_window_state_file_path(&working_directory);
        let mut main_window_state = Self {
            working_directory,
            main_window_state_file_path,
            browse_catalog,
            selected_repo_rom_file_paths: Vec::new(),
            selected_direct_rom_file_paths: Vec::new(),
            active_staged_selection_source: None,
            last_attempted_launch_plan: None,
            last_launch_result: None,
            last_error_message: None,
            last_copied_command_label: None,
            pending_launch_receiver: None,
            texture: None,
            active_left_dock_tab: AppDesktopMainWindowLeftDockTab::GameLibrary,
            active_bottom_dock_tab: AppDesktopMainWindowBottomDockTab::LaunchPlan,
        };
        if let Some(state_file_path) = main_window_state.main_window_state_file_path.clone() {
            match load_persisted_main_window_state(&state_file_path) {
                Ok(Some(persisted_state)) => {
                    main_window_state.apply_persisted_state(persisted_state);
                    if let Err(error) = main_window_state.persist_current_state() {
                        main_window_state.last_error_message = Some(error.message().to_owned());
                    }
                }
                Ok(None) => {}
                Err(error) => main_window_state.last_error_message = Some(error.message().to_owned()),
            }
        }

        main_window_state
    }

    fn apply_persisted_state(
        &mut self,
        persisted_state: AppDesktopMainWindowPersistedState,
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
    }

    fn build_persisted_state(&self) -> AppDesktopMainWindowPersistedState {
        AppDesktopMainWindowPersistedState {
            selected_repo_rom_file_paths: self.selected_repo_rom_file_paths.clone(),
            selected_direct_rom_file_paths: self.selected_direct_rom_file_paths.clone(),
            active_staged_selection_source: self.active_staged_selection_source(),
            last_successful_launch_record: self
                .last_launch_result
                .as_ref()
                .map(|last_launch_result| AppDesktopMainWindowPersistedLaunchRecord {
                    launch_plan: last_launch_result.launch_plan.clone(),
                    headless_output: last_launch_result.headless_output.clone(),
                }),
        }
    }

    fn restore_last_successful_launch_record(
        &mut self,
        last_successful_launch_record: AppDesktopMainWindowPersistedLaunchRecord,
    ) {
        self.last_attempted_launch_plan = Some(last_successful_launch_record.launch_plan.clone());
        match load_gba_bitmap_capture_from_file(
            last_successful_launch_record
                .launch_plan
                .bitmap_output_file_path(),
        ) {
            Ok(bitmap_capture) => {
                self.last_error_message = None;
                self.last_launch_result = Some(AppDesktopMainWindowLaunchResult {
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

    fn persist_current_state(&self) -> Result<(), DolrusError> {
        let Some(state_file_path) = self.main_window_state_file_path.as_deref() else {
            return Ok(());
        };

        save_persisted_main_window_state(state_file_path, &self.build_persisted_state())
    }

    fn persist_current_state_or_record_error(&mut self) {
        if let Err(error) = self.persist_current_state() {
            self.last_error_message = Some(error.message().to_owned());
        }
    }

    pub(crate) fn refresh_browse_catalog(&mut self) -> Result<(), DolrusError> {
        self.browse_catalog = load_gba_game_library_browse_catalog(&self.working_directory)?;
        retain_selected_repo_rom_file_paths_in_catalog(&mut self.selected_repo_rom_file_paths, &self.browse_catalog);
        self.refresh_active_staged_selection_source();
        self.persist_current_state_or_record_error();
        Ok(())
    }

    pub(crate) fn refresh_browse_catalog_or_record_error(&mut self) {
        if let Err(error) = self.refresh_browse_catalog() {
            self.last_error_message = Some(error.message().to_owned());
        }
    }

    pub(crate) fn launch_selected_repo_roms(&mut self) {
        let selected_rom_file_paths = self.selected_repo_rom_file_paths.clone();
        if selected_rom_file_paths.is_empty() {
            self.last_error_message = Some("Select at least one repo GBA ROM before launching.".to_owned());
            return;
        }

        self.set_active_staged_selection_source(AppDesktopMainWindowStagedSelectionSource::RepoSelection);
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
        self.set_active_staged_selection_source(AppDesktopMainWindowStagedSelectionSource::RepoSelection);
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

    pub(crate) fn pick_direct_rom_file_selection(&mut self) {
        match pick_gba_rom_file_paths(&self.working_directory) {
            Ok(Some(selected_rom_file_paths)) => {
                self.selected_direct_rom_file_paths = selected_rom_file_paths;
                self.set_active_staged_selection_source(AppDesktopMainWindowStagedSelectionSource::PickedFiles);
                self.last_error_message = None;
                self.last_copied_command_label = None;
                self.persist_current_state_or_record_error();
            }
            Ok(None) => {}
            Err(error) => self.last_error_message = Some(error.message().to_owned()),
        }
    }

    pub(crate) fn launch_selected_direct_rom_files(&mut self) {
        if self.selected_direct_rom_file_paths.is_empty() {
            self.last_error_message = Some("Pick at least one direct GBA ROM file before launching.".to_owned());
            return;
        }

        self.set_active_staged_selection_source(AppDesktopMainWindowStagedSelectionSource::PickedFiles);
        self.start_launch_for_selected_rom_file_paths(self.selected_direct_rom_file_paths.clone());
    }

    pub(crate) fn launch_active_staged_selection(&mut self) {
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
            self.last_error_message = Some("A GBA launch is already running in the native main window.".to_owned());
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
        self.persist_current_state_or_record_error();
    }

    pub(crate) fn poll_pending_launch_result(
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
                self.record_failed_launch_attempt("The native main window lost its background GBA launch worker.".to_owned());
                context.request_repaint();
            }
        }
    }

    fn record_failed_launch_attempt(
        &mut self,
        error_message: String,
    ) {
        self.last_error_message = Some(error_message);
        self.persist_current_state_or_record_error();
    }

    pub(crate) fn status_line(&self) -> String {
        build_main_window_status_line(
            self.pending_launch_receiver.is_some(),
            self.last_launch_result.as_ref(),
            self.last_error_message.as_deref(),
        )
    }

    fn open_active_staged_selection_button_label(active_staged_selection_source: Option<AppDesktopMainWindowStagedSelectionSource>) -> &'static str {
        match active_staged_selection_source {
            Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection) => "Open Active Repo Selection",
            Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles) => "Open Active Picked Files",
            None => "Open Active Selection",
        }
    }

    pub(crate) fn active_staged_selection_summary_line(
        &self,
        active_staged_selection_source: Option<AppDesktopMainWindowStagedSelectionSource>,
    ) -> String {
        match active_staged_selection_source {
            Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection) => format!(
                "Active launch target: repo selection in its current console order ({} GBA console{}).",
                self.selected_repo_rom_file_paths.len(),
                plural_suffix(self.selected_repo_rom_file_paths.len()),
            ),
            Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles) => format!(
                "Active launch target: picked-file selection in its current console order ({} GBA console{}).",
                self.selected_direct_rom_file_paths.len(),
                plural_suffix(self.selected_direct_rom_file_paths.len()),
            ),
            None => "Stage repo ROMs or picked files to enable one-click active launch.".to_owned(),
        }
    }

    fn staged_selection_activity_lines(
        &self,
        active_staged_selection_source: Option<AppDesktopMainWindowStagedSelectionSource>,
    ) -> Vec<String> {
        match active_staged_selection_source {
            Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection) => vec![
                format!(
                    "Active staged source: repo selection ({} GBA console{}).",
                    self.selected_repo_rom_file_paths.len(),
                    plural_suffix(self.selected_repo_rom_file_paths.len()),
                ),
                format!(
                    "Use '{}' to launch the active repo selection.",
                    build_launch_button_label(AppDesktopMainWindowStagedSelectionSource::RepoSelection, active_staged_selection_source)
                ),
            ],
            Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles) => vec![
                format!(
                    "Active staged source: picked-file selection ({} GBA console{}).",
                    self.selected_direct_rom_file_paths.len(),
                    plural_suffix(self.selected_direct_rom_file_paths.len()),
                ),
                format!(
                    "Use '{}' to launch the active picked-file selection.",
                    build_launch_button_label(AppDesktopMainWindowStagedSelectionSource::PickedFiles, active_staged_selection_source)
                ),
            ],
            None => vec![
                "No GBA selection is currently staged for launch.".to_owned(),
                "Select repo ROMs or pick ROM files to prepare a launch.".to_owned(),
            ],
        }
    }

    pub(crate) fn active_staged_selection_source(&self) -> Option<AppDesktopMainWindowStagedSelectionSource> {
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
        staged_selection_source: AppDesktopMainWindowStagedSelectionSource,
    ) {
        self.active_staged_selection_source = resolve_active_staged_selection_source(
            Some(staged_selection_source),
            !self.selected_repo_rom_file_paths.is_empty(),
            !self.selected_direct_rom_file_paths.is_empty(),
        );
    }

    pub(crate) fn make_staged_selection_source_active(
        &mut self,
        staged_selection_source: AppDesktopMainWindowStagedSelectionSource,
    ) {
        self.set_active_staged_selection_source(staged_selection_source);
        self.persist_current_state_or_record_error();
    }

    pub(crate) fn clear_selected_repo_roms(&mut self) {
        self.selected_repo_rom_file_paths.clear();
        self.refresh_active_staged_selection_source();
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    pub(crate) fn clear_selected_direct_rom_files(&mut self) {
        self.selected_direct_rom_file_paths.clear();
        self.refresh_active_staged_selection_source();
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    pub(crate) fn select_all_repo_roms(&mut self) {
        self.selected_repo_rom_file_paths = self
            .browse_catalog
            .rom_entries()
            .iter()
            .map(|browse_entry| browse_entry.cartridge_rom_file_path().to_path_buf())
            .collect();
        self.set_active_staged_selection_source(AppDesktopMainWindowStagedSelectionSource::RepoSelection);
        self.last_error_message = None;
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    pub(crate) fn make_repo_selection_active(&mut self) {
        self.make_staged_selection_source_active(AppDesktopMainWindowStagedSelectionSource::RepoSelection);
    }

    pub(crate) fn make_direct_selection_active(&mut self) {
        self.make_staged_selection_source_active(AppDesktopMainWindowStagedSelectionSource::PickedFiles);
    }

    pub(crate) fn has_repo_selection(&self) -> bool {
        !self.selected_repo_rom_file_paths.is_empty()
    }

    pub(crate) fn has_direct_selection(&self) -> bool {
        !self.selected_direct_rom_file_paths.is_empty()
    }

    pub(crate) fn has_active_selection(&self) -> bool {
        self.active_staged_selection_source().is_some()
    }

    pub(crate) fn launch_in_progress(&self) -> bool {
        self.pending_launch_receiver.is_some()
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
            self.texture = Some(context.load_texture("app-desktop-main-window-bitmap-capture", color_image, egui::TextureOptions::NEAREST));
        }

        self.texture.as_ref()
    }

    fn show_workspace_title_bar(
        &self,
        user_interface: &mut egui::Ui,
        workspace_theme: AppDesktopWorkspaceTheme,
    ) {
        let (allocated_rectangle, response) =
            user_interface.allocate_exact_size(egui::vec2(user_interface.available_width(), MAIN_WINDOW_TITLE_BAR_HEIGHT), Sense::empty());

        user_interface.painter().rect_filled(
            allocated_rectangle,
            CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 },
            workspace_theme.background_primary,
        );

        let builder = egui::UiBuilder::new()
            .max_rect(allocated_rectangle)
            .layout(egui::Layout::left_to_right(egui::Align::Center));
        let mut child_user_interface = user_interface.new_child(builder);
        let context = user_interface.ctx().clone();
        let mut buttons_rectangle: Option<Rect> = None;

        child_user_interface.set_clip_rect(allocated_rectangle);
        child_user_interface.add_space(8.0);
        child_user_interface.label(
            RichText::new("Dolrus")
                .strong()
                .size(18.0)
                .color(workspace_theme.foreground),
        );
        child_user_interface.add_space(8.0);
        child_user_interface.small(RichText::new("Workspace").color(workspace_theme.foreground_preview));
        child_user_interface.add_space(child_user_interface.available_width());

        child_user_interface.with_layout(egui::Layout::right_to_left(egui::Align::Center), |user_interface| {
            let button_size = egui::vec2(36.0, 32.0);

            let close_button = user_interface.add_sized(
                button_size,
                egui::Button::new(RichText::new("×").size(16.0))
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE),
            );
            if close_button.clicked() {
                context.send_viewport_cmd(egui::ViewportCommand::Close);
            }

            let maximize_button = user_interface.add_sized(
                button_size,
                egui::Button::new(RichText::new("□").size(13.0))
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE),
            );
            if maximize_button.clicked() {
                let is_maximized = context.input(|input_state| input_state.viewport().maximized.unwrap_or(false));
                context.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
            }

            let minimize_button = user_interface.add_sized(
                button_size,
                egui::Button::new(RichText::new("—").size(14.0))
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE),
            );
            if minimize_button.clicked() {
                context.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }

            buttons_rectangle = Some(
                close_button
                    .rect
                    .union(maximize_button.rect)
                    .union(minimize_button.rect),
            );
        });

        let right_edge = buttons_rectangle
            .map(|rectangle| rectangle.min.x)
            .unwrap_or(allocated_rectangle.max.x);
        let drag_rectangle = Rect::from_min_max(allocated_rectangle.min, pos2(right_edge, allocated_rectangle.max.y));
        let drag_response = user_interface.interact(drag_rectangle, Id::new("dolrus_workspace_titlebar"), Sense::click_and_drag());
        if drag_response.drag_started() {
            context.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if drag_response.double_clicked() {
            let is_maximized = context.input(|input_state| input_state.viewport().maximized.unwrap_or(false));
            context.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
        }

        let _ = response;
    }

    pub(crate) fn show_toolbar_contents(
        &mut self,
        user_interface: &mut egui::Ui,
    ) {
        let active_staged_selection_source = self.active_staged_selection_source();
        let repo_selection_is_staged = !self.selected_repo_rom_file_paths.is_empty();
        let picked_file_selection_is_staged = !self.selected_direct_rom_file_paths.is_empty();
        let launch_in_progress = self.pending_launch_receiver.is_some();
        let active_selection_is_staged = active_staged_selection_source.is_some();

        user_interface.horizontal_wrapped(|user_interface| {
            if user_interface
                .add_enabled(
                    !launch_in_progress && active_selection_is_staged,
                    egui::Button::new(Self::open_active_staged_selection_button_label(active_staged_selection_source)),
                )
                .clicked()
            {
                self.launch_active_staged_selection();
            }

            if user_interface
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

            if user_interface
                .add_enabled(
                    !launch_in_progress && !self.browse_catalog.rom_entries().is_empty(),
                    egui::Button::new("Select All"),
                )
                .clicked()
            {
                self.select_all_repo_roms();
            }

            if user_interface
                .add_enabled(!launch_in_progress && repo_selection_is_staged, egui::Button::new("Clear Selection"))
                .clicked()
            {
                self.clear_selected_repo_roms();
            }

            if user_interface
                .add_enabled(
                    !launch_in_progress
                        && should_show_make_active_button(
                            AppDesktopMainWindowStagedSelectionSource::RepoSelection,
                            active_staged_selection_source,
                            repo_selection_is_staged,
                            picked_file_selection_is_staged,
                        ),
                    egui::Button::new("Make Repo Active"),
                )
                .clicked()
            {
                self.make_staged_selection_source_active(AppDesktopMainWindowStagedSelectionSource::RepoSelection);
            }

            if user_interface
                .add_enabled(
                    !launch_in_progress && repo_selection_is_staged,
                    egui::Button::new(build_launch_button_label(
                        AppDesktopMainWindowStagedSelectionSource::RepoSelection,
                        active_staged_selection_source,
                    )),
                )
                .clicked()
            {
                self.launch_selected_repo_roms();
            }

            if user_interface
                .add_enabled(!launch_in_progress, egui::Button::new("Pick ROM Files"))
                .clicked()
            {
                self.pick_direct_rom_file_selection();
            }

            if user_interface
                .add_enabled(!launch_in_progress && picked_file_selection_is_staged, egui::Button::new("Clear Picked Files"))
                .clicked()
            {
                self.clear_selected_direct_rom_files();
            }

            if user_interface
                .add_enabled(
                    !launch_in_progress
                        && should_show_make_active_button(
                            AppDesktopMainWindowStagedSelectionSource::PickedFiles,
                            active_staged_selection_source,
                            repo_selection_is_staged,
                            picked_file_selection_is_staged,
                        ),
                    egui::Button::new("Make Picked Files Active"),
                )
                .clicked()
            {
                self.make_staged_selection_source_active(AppDesktopMainWindowStagedSelectionSource::PickedFiles);
            }

            if user_interface
                .add_enabled(
                    !launch_in_progress && picked_file_selection_is_staged,
                    egui::Button::new(build_launch_button_label(
                        AppDesktopMainWindowStagedSelectionSource::PickedFiles,
                        active_staged_selection_source,
                    )),
                )
                .clicked()
            {
                self.launch_selected_direct_rom_files();
            }
        });

        user_interface.small(self.active_staged_selection_summary_line(active_staged_selection_source));
        user_interface.small(RichText::new(self.status_line()).color(user_interface.visuals().weak_text_color()));
    }

    fn show_left_dock_tabs(
        &mut self,
        user_interface: &mut egui::Ui,
    ) {
        user_interface.selectable_value(&mut self.active_left_dock_tab, AppDesktopMainWindowLeftDockTab::GameLibrary, "Game Library");
        user_interface.selectable_value(&mut self.active_left_dock_tab, AppDesktopMainWindowLeftDockTab::StagedSessions, "Staging");
    }

    pub(crate) fn show_game_library_contents(
        &mut self,
        user_interface: &mut egui::Ui,
    ) {
        if self.browse_catalog.rom_entries().is_empty() {
            Frame::new()
                .fill(user_interface.visuals().faint_bg_color)
                .stroke(user_interface.visuals().widgets.noninteractive.bg_stroke)
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(12))
                .show(user_interface, |user_interface| {
                    user_interface.vertical_centered(|user_interface| {
                        user_interface.heading("Library Empty");
                        user_interface.label("No repo GBA ROMs are currently available.");
                        user_interface.small("Use 'Pick ROM Files' to stage ROMs outside the game library.");
                    });
                });
            return;
        }

        let browse_entries = self.browse_catalog.rom_entries().to_vec();
        egui::ScrollArea::vertical().show(user_interface, |user_interface| {
            user_interface.spacing_mut().item_spacing.y = 10.0;

            for browse_entry in browse_entries {
                let rom_file_path = browse_entry.cartridge_rom_file_path().to_path_buf();
                let selected = self.selected_repo_rom_file_paths.contains(&rom_file_path);
                let save_status = if browse_entry.cartridge_save_file_exists() {
                    "Save present"
                } else {
                    "Save missing"
                };
                let card_fill = if selected {
                    user_interface.visuals().selection.bg_fill
                } else {
                    user_interface.visuals().faint_bg_color
                };
                let card_stroke = if selected {
                    user_interface.visuals().selection.stroke
                } else {
                    user_interface.visuals().widgets.noninteractive.bg_stroke
                };
                let mut toggled = false;

                Frame::new()
                    .fill(card_fill)
                    .stroke(card_stroke)
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(10))
                    .show(user_interface, |user_interface| {
                        user_interface.horizontal(|user_interface| {
                            user_interface.vertical(|user_interface| {
                                user_interface.label(RichText::new(browse_entry.cartridge_rom_file_name()).strong());
                                user_interface.small(RichText::new(save_status).color(if browse_entry.cartridge_save_file_exists() {
                                    user_interface.visuals().weak_text_color()
                                } else {
                                    user_interface.visuals().error_fg_color
                                }));
                            });

                            user_interface.with_layout(egui::Layout::right_to_left(egui::Align::Center), |user_interface| {
                                let button_label = if selected { "Selected" } else { "Select" };
                                if user_interface
                                    .add(egui::Button::new(button_label).selected(selected))
                                    .clicked()
                                {
                                    toggled = true;
                                }
                            });
                        });
                        user_interface.add_space(6.0);
                        user_interface.small(RichText::new("ROM").strong());
                        user_interface.monospace(browse_entry.cartridge_rom_file_path().display().to_string());
                        user_interface.add_space(4.0);
                        user_interface.small(RichText::new("Save").strong());
                        user_interface.monospace(browse_entry.cartridge_save_file_path().display().to_string());
                    });

                if toggled {
                    if selected {
                        self.remove_selected_repo_rom_file_path(&rom_file_path);
                    } else {
                        self.add_selected_repo_rom_file_path(&rom_file_path);
                    }
                }
            }
        });
    }

    pub(crate) fn show_staged_session_contents(
        &mut self,
        user_interface: &mut egui::Ui,
    ) {
        user_interface.label(RichText::new("Repo Library Launch Order").strong());
        user_interface.small("Selected repo ROMs launch in the order shown here.");
        user_interface.add_space(6.0);

        if self.selected_repo_rom_file_paths.is_empty() {
            Frame::new()
                .fill(user_interface.visuals().faint_bg_color)
                .stroke(user_interface.visuals().widgets.noninteractive.bg_stroke)
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(10))
                .show(user_interface, |user_interface| {
                    user_interface.label("No repo GBA ROMs are currently selected.");
                });
        } else {
            let selected_repo_rom_file_paths = self.selected_repo_rom_file_paths.clone();
            let mut removed_repo_rom_file_path = None;
            let mut moved_repo_rom_file = None;

            egui::ScrollArea::vertical().show(user_interface, |user_interface| {
                user_interface.spacing_mut().item_spacing.y = 10.0;

                for (console_index, rom_file_path) in selected_repo_rom_file_paths.iter().enumerate() {
                    let browse_entry = self
                        .browse_catalog
                        .rom_entries()
                        .iter()
                        .find(|browse_entry| browse_entry.cartridge_rom_file_path() == rom_file_path.as_path());

                    Frame::new()
                        .fill(user_interface.visuals().faint_bg_color)
                        .stroke(user_interface.visuals().widgets.noninteractive.bg_stroke)
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::same(10))
                        .show(user_interface, |user_interface| {
                            user_interface.horizontal_wrapped(|user_interface| {
                                user_interface.label(RichText::new(format!("Console {console_index}")).strong());
                                user_interface.small(RichText::new("Repo").color(user_interface.visuals().weak_text_color()));
                                user_interface.add_space(8.0);
                                if user_interface
                                    .add_enabled(console_index > 0, egui::Button::new("Move Up"))
                                    .clicked()
                                {
                                    moved_repo_rom_file = Some((console_index, console_index - 1));
                                }
                                if user_interface
                                    .add_enabled(console_index + 1 < selected_repo_rom_file_paths.len(), egui::Button::new("Move Down"))
                                    .clicked()
                                {
                                    moved_repo_rom_file = Some((console_index, console_index + 1));
                                }
                                if user_interface.button("Remove").clicked() {
                                    removed_repo_rom_file_path = Some(rom_file_path.clone());
                                }
                            });
                            user_interface.add_space(6.0);

                            if let Some(browse_entry) = browse_entry {
                                let save_status = if browse_entry.cartridge_save_file_exists() {
                                    "Save present"
                                } else {
                                    "Save missing"
                                };
                                user_interface.label(browse_entry.cartridge_rom_file_name());
                                user_interface.small(RichText::new(save_status).color(if browse_entry.cartridge_save_file_exists() {
                                    user_interface.visuals().weak_text_color()
                                } else {
                                    user_interface.visuals().error_fg_color
                                }));
                                user_interface.add_space(4.0);
                                user_interface.small(RichText::new("ROM").strong());
                                user_interface.monospace(browse_entry.cartridge_rom_file_path().display().to_string());
                                user_interface.add_space(4.0);
                                user_interface.small(RichText::new("Save").strong());
                                user_interface.monospace(browse_entry.cartridge_save_file_path().display().to_string());
                            } else {
                                user_interface.small(RichText::new("ROM").strong());
                                user_interface.monospace(rom_file_path.display().to_string());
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

        user_interface.add_space(12.0);
        user_interface.label(RichText::new("Picked File Launch Order").strong());
        user_interface.small("Picked ROM files launch in the order shown here.");
        user_interface.add_space(6.0);

        if self.selected_direct_rom_file_paths.is_empty() {
            Frame::new()
                .fill(user_interface.visuals().faint_bg_color)
                .stroke(user_interface.visuals().widgets.noninteractive.bg_stroke)
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(10))
                .show(user_interface, |user_interface| {
                    user_interface.label("No direct GBA ROM files are currently staged.");
                    user_interface.small("Use 'Pick ROM Files' to select ROMs outside the repo game library.");
                });
            return;
        }

        let mut removed_rom_file_path = None;
        let mut moved_direct_rom_file = None;
        egui::ScrollArea::vertical().show(user_interface, |user_interface| {
            user_interface.spacing_mut().item_spacing.y = 10.0;

            for (console_index, rom_file_path) in self.selected_direct_rom_file_paths.iter().enumerate() {
                Frame::new()
                    .fill(user_interface.visuals().faint_bg_color)
                    .stroke(user_interface.visuals().widgets.noninteractive.bg_stroke)
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(10))
                    .show(user_interface, |user_interface| {
                        user_interface.horizontal_wrapped(|user_interface| {
                            user_interface.label(RichText::new(format!("Console {console_index}")).strong());
                            user_interface.small(RichText::new("Picked").color(user_interface.visuals().weak_text_color()));
                            user_interface.add_space(8.0);
                            if user_interface
                                .add_enabled(console_index > 0, egui::Button::new("Move Up"))
                                .clicked()
                            {
                                moved_direct_rom_file = Some((console_index, console_index - 1));
                            }
                            if user_interface
                                .add_enabled(console_index + 1 < self.selected_direct_rom_file_paths.len(), egui::Button::new("Move Down"))
                                .clicked()
                            {
                                moved_direct_rom_file = Some((console_index, console_index + 1));
                            }
                            if user_interface.button("Remove").clicked() {
                                removed_rom_file_path = Some(rom_file_path.clone());
                            }
                        });
                        user_interface.add_space(6.0);
                        user_interface.small(RichText::new("ROM").strong());
                        user_interface.monospace(rom_file_path.display().to_string());
                        user_interface.add_space(4.0);
                        user_interface.small(RichText::new("Save Output").strong());
                        user_interface.small(format!("{}", rom_file_path.with_extension("sav").display()));
                    });
            }
        });
        if let Some(removed_rom_file_path) = removed_rom_file_path {
            self.remove_selected_direct_rom_file_path(&removed_rom_file_path);
        }
        if let Some((source_console_index, destination_console_index)) = moved_direct_rom_file {
            self.move_selected_direct_rom_file_path(source_console_index, destination_console_index);
        }
    }

    pub(crate) fn show_capture_panel_contents(
        &mut self,
        user_interface: &mut egui::Ui,
        context: &egui::Context,
    ) {
        let Some(texture_handle) = self.texture_handle(context).cloned() else {
            user_interface.vertical_centered(|user_interface| {
                Frame::new()
                    .fill(user_interface.visuals().faint_bg_color)
                    .stroke(user_interface.visuals().widgets.noninteractive.bg_stroke)
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(14))
                    .show(user_interface, |user_interface| {
                        user_interface.vertical_centered(|user_interface| {
                            user_interface.heading("No Capture Yet");
                            user_interface.label("Browse for a game, stage it in the workspace, and launch it.");
                            user_interface.small("The latest published bitmap capture will appear here after the headless bridge completes.");
                        });
                    });
            });
            return;
        };

        let bitmap_capture = &self
            .last_launch_result
            .as_ref()
            .expect("bitmap texture should only exist when a launch result exists")
            .bitmap_capture;
        Frame::new()
            .fill(user_interface.visuals().faint_bg_color)
            .stroke(user_interface.visuals().widgets.noninteractive.bg_stroke)
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::same(10))
            .show(user_interface, |user_interface| {
                user_interface.label(RichText::new("Latest Capture").strong());
                user_interface.small(format!("{} x {} pixels", bitmap_capture.width(), bitmap_capture.height()));
                user_interface.monospace(bitmap_capture.file_path().display().to_string());
            });
        user_interface.add_space(10.0);

        let available_size = user_interface.available_size();
        let bitmap_size = fit_bitmap_into_available_space(available_size, bitmap_capture.width(), bitmap_capture.height());
        let sized_texture = egui::load::SizedTexture::from_handle(&texture_handle);
        let image = egui::Image::from_texture(sized_texture).fit_to_exact_size(bitmap_size);

        user_interface.centered_and_justified(|user_interface| {
            user_interface.add(image);
        });
    }

    pub(crate) fn show_launch_plan_contents(
        &mut self,
        user_interface: &mut egui::Ui,
        context: &egui::Context,
    ) {
        let active_staged_selection_source = self.active_staged_selection_source();

        if let Some(error_message) = &self.last_error_message {
            Frame::new()
                .fill(user_interface.visuals().faint_bg_color)
                .stroke(Stroke::new(1.0, user_interface.visuals().error_fg_color))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(10))
                .show(user_interface, |user_interface| {
                    user_interface.colored_label(user_interface.visuals().error_fg_color, RichText::new(error_message).strong());
                });
        }

        show_main_window_selection_summary(user_interface, &self.staged_selection_activity_lines(active_staged_selection_source));

        let rendered_preview_section = show_active_main_window_command_preview_section(
            user_interface,
            context,
            active_staged_selection_source,
            &self.working_directory,
            &self.browse_catalog,
            &self.selected_repo_rom_file_paths,
            &self.selected_direct_rom_file_paths,
            &mut self.last_copied_command_label,
        );

        let command_lines = build_main_window_command_lines(self.last_attempted_launch_plan.as_ref());
        if !command_lines.is_empty() {
            if rendered_preview_section {
                user_interface.separator();
            }
            user_interface.label("Copy-ready commands for the most recent launch attempt.");
            for command_line in command_lines {
                show_main_window_command_line(user_interface, context, &command_line, &mut self.last_copied_command_label);
            }
        }

        if let Some(last_copied_command_label) = self.last_copied_command_label {
            user_interface
                .small(RichText::new(format!("Copied {last_copied_command_label} to the system clipboard.")).color(user_interface.visuals().weak_text_color()));
        }
    }

    pub(crate) fn show_launch_output_contents(
        &self,
        user_interface: &mut egui::Ui,
    ) {
        let Some(last_launch_result) = &self.last_launch_result else {
            if self.last_attempted_launch_plan.is_some() {
                Frame::new()
                    .fill(user_interface.visuals().faint_bg_color)
                    .stroke(user_interface.visuals().widgets.noninteractive.bg_stroke)
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(10))
                    .show(user_interface, |user_interface| {
                        user_interface.label("The most recent GBA launch attempt did not produce a capture in this window.");
                    });
                return;
            }
            Frame::new()
                .fill(user_interface.visuals().faint_bg_color)
                .stroke(user_interface.visuals().widgets.noninteractive.bg_stroke)
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(10))
                .show(user_interface, |user_interface| {
                    user_interface.label("No completed GBA launch has been recorded in this window yet.");
                });
            return;
        };

        Frame::new()
            .fill(user_interface.visuals().faint_bg_color)
            .stroke(user_interface.visuals().widgets.noninteractive.bg_stroke)
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::same(10))
            .show(user_interface, |user_interface| {
                user_interface.label(RichText::new(format!("GBA consoles: {}.", last_launch_result.launch_plan.console_launch_plans().len())).strong());
                user_interface.small(RichText::new("Bitmap Output").strong());
                user_interface.monospace(
                    last_launch_result
                        .bitmap_capture
                        .file_path()
                        .display()
                        .to_string(),
                );
            });
        user_interface.add_space(8.0);
        user_interface.label(RichText::new("Headless Output").strong());
        Frame::new()
            .fill(user_interface.visuals().extreme_bg_color)
            .stroke(user_interface.visuals().widgets.noninteractive.bg_stroke)
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::same(10))
            .show(user_interface, |user_interface| {
                egui::ScrollArea::vertical().show(user_interface, |user_interface| {
                    if last_launch_result.headless_output.is_empty() {
                        user_interface.label("The headless bridge completed without stdout output.");
                    } else {
                        user_interface.monospace(&last_launch_result.headless_output);
                    }
                });
            });
    }

    fn add_resize_handles(
        context: &egui::Context,
        user_interface: &mut egui::Ui,
    ) {
        let resize_thickness = 4.0;
        let rectangle = user_interface.max_rect();

        Self::handle_resize(
            context,
            user_interface,
            Rect::from_min_max(rectangle.min, pos2(rectangle.min.x + resize_thickness, rectangle.min.y + resize_thickness)),
            "dolrus_resize_top_left",
            egui::ResizeDirection::NorthWest,
        );
        Self::handle_resize(
            context,
            user_interface,
            Rect::from_min_max(
                pos2(rectangle.max.x - resize_thickness, rectangle.min.y),
                pos2(rectangle.max.x, rectangle.min.y + resize_thickness),
            ),
            "dolrus_resize_top_right",
            egui::ResizeDirection::NorthEast,
        );
        Self::handle_resize(
            context,
            user_interface,
            Rect::from_min_max(
                pos2(rectangle.min.x, rectangle.max.y - resize_thickness),
                pos2(rectangle.min.x + resize_thickness, rectangle.max.y),
            ),
            "dolrus_resize_bottom_left",
            egui::ResizeDirection::SouthWest,
        );
        Self::handle_resize(
            context,
            user_interface,
            Rect::from_min_max(pos2(rectangle.max.x - resize_thickness, rectangle.max.y - resize_thickness), rectangle.max),
            "dolrus_resize_bottom_right",
            egui::ResizeDirection::SouthEast,
        );
        Self::handle_resize(
            context,
            user_interface,
            Rect::from_min_max(
                pos2(rectangle.min.x, rectangle.min.y + resize_thickness),
                pos2(rectangle.min.x + resize_thickness, rectangle.max.y - resize_thickness),
            ),
            "dolrus_resize_left",
            egui::ResizeDirection::West,
        );
        Self::handle_resize(
            context,
            user_interface,
            Rect::from_min_max(
                pos2(rectangle.max.x - resize_thickness, rectangle.min.y + resize_thickness),
                pos2(rectangle.max.x, rectangle.max.y - resize_thickness),
            ),
            "dolrus_resize_right",
            egui::ResizeDirection::East,
        );
        Self::handle_resize(
            context,
            user_interface,
            Rect::from_min_max(
                pos2(rectangle.min.x + resize_thickness, rectangle.min.y),
                pos2(rectangle.max.x - resize_thickness, rectangle.min.y + resize_thickness),
            ),
            "dolrus_resize_top",
            egui::ResizeDirection::North,
        );
        Self::handle_resize(
            context,
            user_interface,
            Rect::from_min_max(
                pos2(rectangle.min.x + resize_thickness, rectangle.max.y - resize_thickness),
                pos2(rectangle.max.x - resize_thickness, rectangle.max.y),
            ),
            "dolrus_resize_bottom",
            egui::ResizeDirection::South,
        );
    }

    fn handle_resize(
        context: &egui::Context,
        user_interface: &mut egui::Ui,
        rectangle: Rect,
        id: &str,
        resize_direction: egui::ResizeDirection,
    ) {
        let response: Response = user_interface.interact(rectangle, Id::new(id), Sense::click_and_drag());

        match resize_direction {
            egui::ResizeDirection::North | egui::ResizeDirection::South => {
                response
                    .clone()
                    .on_hover_cursor(egui::CursorIcon::ResizeVertical);
            }
            egui::ResizeDirection::East | egui::ResizeDirection::West => {
                response
                    .clone()
                    .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
            }
            egui::ResizeDirection::NorthEast | egui::ResizeDirection::SouthWest => {
                response.clone().on_hover_cursor(egui::CursorIcon::ResizeNeSw);
            }
            egui::ResizeDirection::NorthWest | egui::ResizeDirection::SouthEast => {
                response.clone().on_hover_cursor(egui::CursorIcon::ResizeNwSe);
            }
        }

        if response.drag_started() {
            context.send_viewport_cmd(egui::ViewportCommand::BeginResize(resize_direction));
        }
    }

    fn show_workspace_shell(
        &mut self,
        context: &egui::Context,
    ) {
        let workspace_theme = AppDesktopWorkspaceTheme::default();

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .stroke(Stroke::new(1.0, workspace_theme.border_blue))
                    .outer_margin(2.0)
                    .corner_radius(CornerRadius::same(8)),
            )
            .show(context, |user_interface| {
                user_interface.style_mut().spacing.item_spacing = egui::vec2(0.0, 0.0);

                egui::TopBottomPanel::top("app-desktop-main-window-title-bar")
                    .exact_height(MAIN_WINDOW_TITLE_BAR_HEIGHT)
                    .show_inside(user_interface, |user_interface| {
                        self.show_workspace_title_bar(user_interface, workspace_theme);
                    });

                egui::TopBottomPanel::top("app-desktop-main-window-toolbar")
                    .exact_height(MAIN_WINDOW_TOOLBAR_HEIGHT)
                    .show_inside(user_interface, |user_interface| {
                        self.show_toolbar_contents(user_interface);
                    });

                egui::TopBottomPanel::bottom("app-desktop-main-window-footer")
                    .exact_height(MAIN_WINDOW_FOOTER_HEIGHT)
                    .show_inside(user_interface, |user_interface| {
                        let (allocated_rectangle, _) =
                            user_interface.allocate_exact_size(egui::vec2(user_interface.available_width(), MAIN_WINDOW_FOOTER_HEIGHT), Sense::empty());
                        user_interface
                            .painter()
                            .rect_filled(allocated_rectangle, CornerRadius { nw: 0, ne: 0, sw: 8, se: 8 }, workspace_theme.border_blue);

                        let builder = egui::UiBuilder::new()
                            .max_rect(allocated_rectangle)
                            .layout(egui::Layout::left_to_right(egui::Align::Center));
                        let mut child_user_interface = user_interface.new_child(builder);
                        child_user_interface.add_space(6.0);
                        child_user_interface.small(RichText::new(self.status_line()).color(workspace_theme.foreground));
                        child_user_interface.separator();
                        child_user_interface.small(
                            RichText::new(self.active_staged_selection_summary_line(self.active_staged_selection_source())).color(workspace_theme.foreground),
                        );
                    });

                egui::TopBottomPanel::bottom("app-desktop-main-window-bottom-dock")
                    .resizable(true)
                    .default_height(240.0)
                    .show_inside(user_interface, |user_interface| {
                        Frame::new()
                            .fill(workspace_theme.background_panel)
                            .stroke(Stroke::new(1.0, workspace_theme.border_blue))
                            .inner_margin(Margin::same(8))
                            .corner_radius(CornerRadius::same(6))
                            .show(user_interface, |user_interface| {
                                user_interface.horizontal(|user_interface| {
                                    user_interface.label(RichText::new("Launch Dock").strong());
                                    user_interface.separator();
                                    user_interface.selectable_value(
                                        &mut self.active_bottom_dock_tab,
                                        AppDesktopMainWindowBottomDockTab::LaunchPlan,
                                        "Launch Plan",
                                    );
                                    user_interface.selectable_value(
                                        &mut self.active_bottom_dock_tab,
                                        AppDesktopMainWindowBottomDockTab::LaunchOutput,
                                        "Launch Output",
                                    );
                                });
                                user_interface.separator();
                                match self.active_bottom_dock_tab {
                                    AppDesktopMainWindowBottomDockTab::LaunchPlan => {
                                        self.show_launch_plan_contents(user_interface, context);
                                    }
                                    AppDesktopMainWindowBottomDockTab::LaunchOutput => {
                                        self.show_launch_output_contents(user_interface);
                                    }
                                }
                            });
                    });

                egui::SidePanel::left("app-desktop-main-window-library")
                    .default_width(360.0)
                    .resizable(true)
                    .show_inside(user_interface, |user_interface| {
                        Frame::new()
                            .fill(workspace_theme.background_panel)
                            .stroke(Stroke::new(1.0, workspace_theme.border_blue))
                            .inner_margin(Margin::same(8))
                            .corner_radius(CornerRadius::same(6))
                            .show(user_interface, |user_interface| {
                                user_interface.horizontal(|user_interface| {
                                    user_interface.label(RichText::new("Workspace Explorer").strong());
                                    user_interface.separator();
                                    self.show_left_dock_tabs(user_interface);
                                });
                                user_interface.separator();
                                match self.active_left_dock_tab {
                                    AppDesktopMainWindowLeftDockTab::GameLibrary => self.show_game_library_contents(user_interface),
                                    AppDesktopMainWindowLeftDockTab::StagedSessions => self.show_staged_session_contents(user_interface),
                                }
                            });
                    });

                egui::CentralPanel::default().show_inside(user_interface, |user_interface| {
                    Frame::new()
                        .fill(workspace_theme.background_panel)
                        .stroke(Stroke::new(1.0, workspace_theme.border_blue))
                        .inner_margin(Margin::same(8))
                        .corner_radius(CornerRadius::same(6))
                        .show(user_interface, |user_interface| {
                            user_interface.horizontal(|user_interface| {
                                user_interface.label(RichText::new("Capture Viewer").strong());
                                user_interface.separator();
                                user_interface.small(RichText::new("Docked session output").color(workspace_theme.foreground_preview));
                            });
                            user_interface.separator();
                            self.show_capture_panel_contents(user_interface, context);
                        });
                });

                Self::add_resize_handles(context, user_interface);
            });
    }
}

impl eframe::App for AppDesktopMainWindowState {
    fn clear_color(
        &self,
        _visuals: &eframe::egui::Visuals,
    ) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(
        &mut self,
        context: &egui::Context,
        _frame: &mut eframe::Frame,
    ) {
        self.poll_pending_launch_result(context);
        self.show_workspace_shell(context);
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
