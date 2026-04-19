#[path = "app_desktop_main_window/app_desktop_main_window_command_preview.rs"]
mod app_desktop_main_window_command_preview;
#[path = "app_desktop_main_window/app_desktop_main_window_game_library_panel.rs"]
mod app_desktop_main_window_game_library_panel;
#[path = "app_desktop_main_window/app_desktop_main_window_launch_execution.rs"]
mod app_desktop_main_window_launch_execution;
#[path = "app_desktop_main_window/app_desktop_main_window_launch_failure.rs"]
mod app_desktop_main_window_launch_failure;
#[path = "app_desktop_main_window/app_desktop_main_window_launch_output_panel.rs"]
mod app_desktop_main_window_launch_output_panel;
#[path = "app_desktop_main_window/app_desktop_main_window_launch_summary.rs"]
mod app_desktop_main_window_launch_summary;
#[path = "app_desktop_main_window/app_desktop_main_window_persistence_gba_only.rs"]
mod app_desktop_main_window_persistence_gba_only;
#[path = "app_desktop_main_window/app_desktop_main_window_selection_state.rs"]
mod app_desktop_main_window_selection_state;
#[path = "app_desktop_main_window/app_desktop_main_window_staged_selection_panel.rs"]
mod app_desktop_main_window_staged_selection_panel;
#[path = "app_desktop_main_window/app_desktop_main_window_workspace_theme.rs"]
mod app_desktop_main_window_workspace_theme;
#[path = "app_desktop_main_window/app_desktop_main_window_workspace_widgets.rs"]
mod app_desktop_main_window_workspace_widgets;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use common_errors::DolrusError;
use eframe::egui::{self, ColorImage, CornerRadius, Frame, Margin, RichText, Stroke, TextureHandle};
use platform_browser_launch::open_html_viewer_file_path_in_default_browser;
use platform_file_dialog::pick_gba_rom_file_path;

use self::app_desktop_main_window_command_preview::show_main_window_selection_summary;
use self::app_desktop_main_window_launch_execution::{
    AppDesktopMainWindowLaunchResult, execute_gba_launch_plan_for_native_main_window, restore_gba_launch_result_without_replay,
};
use self::app_desktop_main_window_launch_failure::AppDesktopMainWindowLaunchFailure;
use self::app_desktop_main_window_persistence_gba_only::{
    AppDesktopMainWindowPersistedLaunchRecord, AppDesktopMainWindowPersistedState, build_main_window_state_file_path, load_persisted_main_window_state,
    save_persisted_main_window_state,
};
use self::app_desktop_main_window_selection_state::{
    AppDesktopMainWindowStagedSelectionSource, build_active_staged_selection_rom_file_paths, resolve_active_staged_selection_source,
    retain_existing_direct_rom_file_paths, retain_selected_repo_rom_file_paths_in_catalog,
};
use self::app_desktop_main_window_workspace_theme::AppDesktopWorkspaceTheme;
use self::app_desktop_main_window_workspace_widgets::{draw_workspace_action_button, fit_bitmap_into_available_space, show_workspace_section_header};
use crate::app_desktop_gba_path_recovery::{normalize_gba_file_path, normalize_gba_launch_plan, normalize_optional_gba_file_path};
use crate::app_desktop_gba_viewer_process::spawn_gba_bitmap_viewer_process_for_file_path;
use crate::app_desktop_repository_root::{current_executable_directory, discover_repository_root};
use crate::{
    AppDesktopGbaBrowseCatalog, AppDesktopGbaLaunchPlan, AppDesktopGbaRenderOutputKind, build_gba_open_bitmap_launch_plan,
    build_gba_open_html_and_bitmap_launch_plan, build_gba_open_launch_plan, load_gba_game_library_browse_catalog,
    load_gba_game_library_browse_catalog_with_inspection,
};

pub struct AppDesktopMainWindowState {
    working_directory: PathBuf,
    main_window_state_file_path: Option<PathBuf>,
    browse_catalog: AppDesktopGbaBrowseCatalog,
    selected_repo_rom_file_paths: Vec<PathBuf>,
    selected_direct_rom_file_paths: Vec<PathBuf>,
    active_staged_selection_source: Option<AppDesktopMainWindowStagedSelectionSource>,
    last_attempted_launch_plan: Option<AppDesktopGbaLaunchPlan>,
    last_launch_result: Option<AppDesktopMainWindowLaunchResult>,
    last_launch_failure: Option<AppDesktopMainWindowLaunchFailure>,
    last_error_message: Option<String>,
    last_copied_command_label: Option<&'static str>,
    pending_browse_catalog_metadata_receiver: Option<Receiver<Result<AppDesktopGbaBrowseCatalog, DolrusError>>>,
    pending_launch_receiver: Option<Receiver<Result<AppDesktopMainWindowLaunchResult, DolrusError>>>,
    texture: Option<TextureHandle>,
    preferred_render_output_kind: AppDesktopGbaRenderOutputKind,
    use_repo_gba_bios: bool,
}

impl AppDesktopMainWindowState {
    const GBA_STARTUP_SKIP_BIOS_LABEL: &'static str = "Skip BIOS";
    const GBA_STARTUP_REPO_BIOS_LABEL: &'static str = "Use Repo BIOS";

    pub fn new(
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
            last_launch_failure: None,
            last_error_message: None,
            last_copied_command_label: None,
            pending_browse_catalog_metadata_receiver: None,
            pending_launch_receiver: None,
            texture: None,
            preferred_render_output_kind: AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture,
            use_repo_gba_bios: false,
        };
        if let Some(state_file_path) = main_window_state.main_window_state_file_path.clone() {
            match load_persisted_main_window_state(&state_file_path) {
                Ok(Some(persisted_state)) => {
                    main_window_state.apply_persisted_state(persisted_state);
                    main_window_state.normalize_selection_to_single_launch_target();
                    main_window_state.preferred_render_output_kind = AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture;
                    if let Err(error) = main_window_state.persist_current_state() {
                        main_window_state.last_error_message = Some(error.message().to_owned());
                    }
                }
                Ok(None) => {}
                Err(error) => main_window_state.last_error_message = Some(error.message().to_owned()),
            }
        }

        main_window_state.start_browse_catalog_metadata_enrichment();
        main_window_state
    }

    fn apply_persisted_state(
        &mut self,
        persisted_state: AppDesktopMainWindowPersistedState,
    ) {
        let repository_root = discover_repository_root(&self.working_directory, current_executable_directory().as_deref());
        self.selected_repo_rom_file_paths = persisted_state
            .selected_repo_rom_file_paths
            .into_iter()
            .map(|selected_repo_rom_file_path| normalize_gba_file_path(selected_repo_rom_file_path.as_path(), repository_root.as_deref()))
            .collect();
        retain_selected_repo_rom_file_paths_in_catalog(&mut self.selected_repo_rom_file_paths, &self.browse_catalog);
        self.selected_direct_rom_file_paths = persisted_state.selected_direct_rom_file_paths;
        retain_existing_direct_rom_file_paths(&mut self.selected_direct_rom_file_paths);
        self.active_staged_selection_source = resolve_active_staged_selection_source(
            persisted_state.active_staged_selection_source,
            !self.selected_repo_rom_file_paths.is_empty(),
            !self.selected_direct_rom_file_paths.is_empty(),
        );
        self.preferred_render_output_kind = persisted_state.preferred_render_output_kind;
        self.use_repo_gba_bios = persisted_state.use_repo_gba_bios;
        if let Some(last_successful_launch_record) = persisted_state.last_successful_launch_record {
            self.restore_last_successful_launch_record(last_successful_launch_record);
        }
        if let Some(last_launch_failure) = persisted_state.last_launch_failure {
            self.restore_last_launch_failure(last_launch_failure);
        }
    }

    fn normalize_selection_to_single_launch_target(&mut self) {
        self.selected_repo_rom_file_paths.truncate(1);
        self.selected_direct_rom_file_paths.truncate(1);

        match self.active_staged_selection_source() {
            Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection) => {
                self.selected_direct_rom_file_paths.clear();
                self.active_staged_selection_source = Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection);
            }
            Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles) => {
                self.selected_repo_rom_file_paths.clear();
                self.active_staged_selection_source = Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles);
            }
            None => {
                if self.selected_repo_rom_file_paths.is_empty() {
                    self.selected_direct_rom_file_paths.truncate(1);
                    if self.selected_direct_rom_file_paths.is_empty() {
                        self.active_staged_selection_source = None;
                    } else {
                        self.active_staged_selection_source = Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles);
                    }
                } else {
                    self.selected_direct_rom_file_paths.clear();
                    self.active_staged_selection_source = Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection);
                }
            }
        }
    }

    fn build_persisted_state(&self) -> AppDesktopMainWindowPersistedState {
        AppDesktopMainWindowPersistedState {
            selected_repo_rom_file_paths: self.selected_repo_rom_file_paths.clone(),
            selected_direct_rom_file_paths: self.selected_direct_rom_file_paths.clone(),
            active_staged_selection_source: self.active_staged_selection_source(),
            preferred_render_output_kind: self.preferred_render_output_kind,
            use_repo_gba_bios: self.use_repo_gba_bios,
            last_successful_launch_record: self
                .last_launch_result
                .as_ref()
                .map(|last_launch_result| AppDesktopMainWindowPersistedLaunchRecord {
                    launch_plan: last_launch_result.launch_plan.clone(),
                    headless_output: last_launch_result.headless_output.clone(),
                    opened_html_viewer_file_path: last_launch_result.opened_html_viewer_file_path.clone(),
                    html_viewer_open_error_message: last_launch_result.html_viewer_open_error_message.clone(),
                }),
            last_launch_failure: self.last_launch_failure.clone(),
        }
    }

    fn restore_last_successful_launch_record(
        &mut self,
        last_successful_launch_record: AppDesktopMainWindowPersistedLaunchRecord,
    ) {
        let repository_root = discover_repository_root(&self.working_directory, current_executable_directory().as_deref());
        let AppDesktopMainWindowPersistedLaunchRecord {
            launch_plan,
            headless_output,
            opened_html_viewer_file_path,
            html_viewer_open_error_message,
        } = last_successful_launch_record;
        let normalized_launch_plan = normalize_gba_launch_plan(&launch_plan, repository_root.as_deref());
        let normalized_opened_html_viewer_file_path = normalize_optional_gba_file_path(opened_html_viewer_file_path.as_deref(), repository_root.as_deref());
        match restore_gba_launch_result_without_replay(
            normalized_launch_plan,
            headless_output,
            normalized_opened_html_viewer_file_path,
            html_viewer_open_error_message,
        ) {
            Ok(restored_launch_result) => {
                self.last_attempted_launch_plan = Some(restored_launch_result.launch_plan.clone());
                self.last_launch_failure = None;
                self.last_error_message = None;
                self.last_launch_result = Some(restored_launch_result);
            }
            Err(error) => {
                self.last_attempted_launch_plan = None;
                self.last_launch_failure = None;
                self.last_launch_result = None;
                self.last_error_message = Some(format!(
                    "app-desktop could not restore the last successful native GBA launch: {}",
                    error.message()
                ));
            }
        }
    }

    fn restore_last_launch_failure(
        &mut self,
        last_launch_failure: AppDesktopMainWindowLaunchFailure,
    ) {
        let repository_root = discover_repository_root(&self.working_directory, current_executable_directory().as_deref());
        self.last_launch_failure = Some(AppDesktopMainWindowLaunchFailure {
            error_message: last_launch_failure.error_message,
            attempted_rom_file_paths: last_launch_failure
                .attempted_rom_file_paths
                .into_iter()
                .map(|attempted_rom_file_path| normalize_gba_file_path(attempted_rom_file_path.as_path(), repository_root.as_deref()))
                .collect(),
            attempted_launch_plan: last_launch_failure
                .attempted_launch_plan
                .map(|attempted_launch_plan| normalize_gba_launch_plan(&attempted_launch_plan, repository_root.as_deref())),
        });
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
        self.last_error_message = None;
        self.last_copied_command_label = None;
        self.start_browse_catalog_metadata_enrichment();
        self.persist_current_state_or_record_error();
        Ok(())
    }

    pub fn refresh_browse_catalog_or_record_error(&mut self) {
        if let Err(error) = self.refresh_browse_catalog() {
            self.last_error_message = Some(error.message().to_owned());
        }
    }

    pub fn launch_selected_repo_roms(&mut self) {
        let selected_rom_file_paths = self.selected_repo_rom_file_paths.clone();
        if selected_rom_file_paths.is_empty() {
            self.last_error_message = Some("Choose a repo game before launching.".to_owned());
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
            .first()
            .is_some_and(|existing_rom_file_path| existing_rom_file_path == selected_rom_file_path)
            && self.selected_direct_rom_file_paths.is_empty()
        {
            return;
        }

        self.selected_repo_rom_file_paths = vec![selected_rom_file_path.to_path_buf()];
        self.selected_direct_rom_file_paths.clear();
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

    pub fn pick_direct_rom_file_selection(&mut self) {
        match pick_gba_rom_file_path(&self.working_directory) {
            Ok(Some(selected_rom_file_path)) => {
                self.selected_direct_rom_file_paths = vec![selected_rom_file_path];
                self.selected_repo_rom_file_paths.clear();
                self.set_active_staged_selection_source(AppDesktopMainWindowStagedSelectionSource::PickedFiles);
                self.last_error_message = None;
                self.last_copied_command_label = None;
                self.persist_current_state_or_record_error();
            }
            Ok(None) => {}
            Err(error) => self.last_error_message = Some(error.message().to_owned()),
        }
    }

    pub fn launch_selected_direct_rom_files(&mut self) {
        if self.selected_direct_rom_file_paths.is_empty() {
            self.last_error_message = Some("Pick a ROM before launching.".to_owned());
            return;
        }

        self.set_active_staged_selection_source(AppDesktopMainWindowStagedSelectionSource::PickedFiles);
        self.start_launch_for_selected_rom_file_paths(self.selected_direct_rom_file_paths.clone());
    }

    pub fn launch_active_staged_selection(&mut self) {
        let active_staged_selection_source = self.active_staged_selection_source();
        let Some(selected_rom_file_paths) = build_active_staged_selection_rom_file_paths(
            active_staged_selection_source,
            &self.selected_repo_rom_file_paths,
            &self.selected_direct_rom_file_paths,
        ) else {
            self.last_error_message = Some("Choose a game in Game Library or browse for a ROM file before launching.".to_owned());
            return;
        };

        let Some(active_staged_selection_source) = active_staged_selection_source else {
            self.last_error_message = Some("Choose a game in Game Library or browse for a ROM file before launching.".to_owned());
            return;
        };

        self.set_active_staged_selection_source(active_staged_selection_source);
        self.start_launch_for_selected_rom_file_paths(selected_rom_file_paths);
    }

    pub fn launch_last_successful_gba_launch_again(&mut self) {
        let launch_plan = match self.build_last_successful_gba_launch_plan_for_rerun() {
            Ok(launch_plan) => launch_plan,
            Err(error) => {
                self.last_error_message = Some(error.message().to_owned());
                return;
            }
        };

        self.start_launch_for_plan(launch_plan);
    }

    pub fn launch_last_failed_gba_launch_again(&mut self) {
        let launch_plan = match self.build_last_failed_gba_launch_plan_for_retry() {
            Ok(launch_plan) => launch_plan,
            Err(error) => {
                self.last_error_message = Some(error.message().to_owned());
                return;
            }
        };

        self.start_launch_for_plan(launch_plan);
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

    fn start_launch_for_selected_rom_file_paths(
        &mut self,
        selected_rom_file_paths: Vec<PathBuf>,
    ) {
        let launch_plan = match self.build_launch_plan_for_selected_rom_file_paths(&selected_rom_file_paths) {
            Ok(launch_plan) => launch_plan,
            Err(error) => {
                self.record_failed_launch_attempt_without_launch_plan(error.message().to_owned(), selected_rom_file_paths);
                return;
            }
        };

        self.start_launch_for_plan(launch_plan);
    }

    fn start_launch_for_plan(
        &mut self,
        launch_plan: AppDesktopGbaLaunchPlan,
    ) {
        if self.background_task_in_progress() {
            self.last_error_message = Some("A GBA launch is already running in the native main window.".to_owned());
            return;
        }

        self.last_attempted_launch_plan = Some(launch_plan.clone());
        self.last_launch_failure = None;
        self.last_error_message = None;
        self.last_copied_command_label = None;

        let working_directory = self.working_directory.clone();
        let (launch_result_sender, launch_result_receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let launch_result = execute_gba_launch_plan_for_native_main_window(&working_directory, launch_plan);
            let _ = launch_result_sender.send(launch_result);
        });
        self.pending_launch_receiver = Some(launch_result_receiver);
        self.persist_current_state_or_record_error();
    }

    fn build_last_successful_gba_launch_plan_for_rerun(&self) -> Result<AppDesktopGbaLaunchPlan, DolrusError> {
        self.last_launch_result
            .as_ref()
            .map(|last_launch_result| last_launch_result.launch_plan.clone())
            .ok_or_else(|| DolrusError::new("app-desktop could not rerun the last GBA launch because no successful launch is available yet."))
    }

    fn build_last_failed_gba_launch_plan_for_retry(&self) -> Result<AppDesktopGbaLaunchPlan, DolrusError> {
        let Some(last_launch_failure) = self.last_launch_failure.as_ref() else {
            return Err(DolrusError::new(
                "app-desktop could not retry the last failed GBA launch because no failed launch is available yet.",
            ));
        };

        last_launch_failure
            .attempted_launch_plan
            .clone()
            .ok_or_else(|| {
                DolrusError::new("app-desktop could not retry the last failed GBA launch because that attempt did not produce a reusable launch plan.")
            })
    }

    pub fn preferred_render_output_kind(&self) -> AppDesktopGbaRenderOutputKind {
        self.preferred_render_output_kind
    }

    pub fn set_preferred_render_output_kind(
        &mut self,
        preferred_render_output_kind: AppDesktopGbaRenderOutputKind,
    ) {
        if self.preferred_render_output_kind == preferred_render_output_kind {
            return;
        }

        self.preferred_render_output_kind = preferred_render_output_kind;
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    pub fn use_repo_gba_bios(&self) -> bool {
        self.use_repo_gba_bios
    }

    pub fn set_use_repo_gba_bios(
        &mut self,
        use_repo_gba_bios: bool,
    ) {
        if self.use_repo_gba_bios == use_repo_gba_bios {
            return;
        }

        self.use_repo_gba_bios = use_repo_gba_bios;
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    fn build_launch_plan_for_selected_rom_file_paths(
        &self,
        selected_rom_file_paths: &[PathBuf],
    ) -> Result<AppDesktopGbaLaunchPlan, DolrusError> {
        match self.preferred_render_output_kind {
            AppDesktopGbaRenderOutputKind::BitmapCapture => {
                build_gba_open_bitmap_launch_plan(&self.working_directory, selected_rom_file_paths, self.use_repo_gba_bios, None)
            }
            AppDesktopGbaRenderOutputKind::HtmlViewer => {
                build_gba_open_launch_plan(&self.working_directory, selected_rom_file_paths, self.use_repo_gba_bios, None)
            }
            AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture => {
                build_gba_open_html_and_bitmap_launch_plan(&self.working_directory, selected_rom_file_paths, self.use_repo_gba_bios, None, None)
            }
        }
    }

    fn last_html_viewer_output_file_path(&self) -> Option<&Path> {
        self.last_launch_result
            .as_ref()
            .and_then(|last_launch_result| last_launch_result.launch_plan.html_viewer_output_file_path())
    }

    fn last_bitmap_capture_file_path(&self) -> Option<&Path> {
        self.last_launch_result
            .as_ref()
            .and_then(|last_launch_result| last_launch_result.bitmap_capture.as_ref())
            .map(|bitmap_capture| bitmap_capture.file_path())
    }

    fn reopen_last_html_viewer_output_or_record_error(&mut self) {
        self.reopen_last_html_viewer_output_with_opener(open_html_viewer_file_path_in_default_browser);
    }

    fn open_last_bitmap_capture_in_native_viewer_or_record_error(&mut self) {
        self.open_last_bitmap_capture_in_native_viewer_with_dependencies(
            || std::env::current_exe().map_err(|error| DolrusError::new(format!("app-desktop could not determine its current executable path: {error}"))),
            spawn_gba_bitmap_viewer_process_for_file_path,
        );
    }

    fn reopen_last_html_viewer_output_with_opener<HtmlViewerFileOpener>(
        &mut self,
        html_viewer_file_opener: HtmlViewerFileOpener,
    ) where
        HtmlViewerFileOpener: FnOnce(&Path, &Path) -> Result<PathBuf, DolrusError>,
    {
        let Some(html_viewer_output_file_path) = self.last_html_viewer_output_file_path().map(Path::to_path_buf) else {
            self.last_error_message =
                Some("app-desktop could not reopen the HTML viewer because the most recent launch did not publish HTML output.".to_owned());
            return;
        };

        match html_viewer_file_opener(&self.working_directory, &html_viewer_output_file_path) {
            Ok(opened_html_viewer_file_path) => {
                if let Some(last_launch_result) = self.last_launch_result.as_mut() {
                    last_launch_result.opened_html_viewer_file_path = Some(opened_html_viewer_file_path);
                    last_launch_result.html_viewer_open_error_message = None;
                }
                self.last_error_message = None;
            }
            Err(error) => {
                if let Some(last_launch_result) = self.last_launch_result.as_mut() {
                    last_launch_result.opened_html_viewer_file_path = None;
                    last_launch_result.html_viewer_open_error_message = Some(error.message().to_owned());
                }
                self.last_error_message = None;
            }
        }

        self.persist_current_state_or_record_error();
    }

    fn open_last_bitmap_capture_in_native_viewer_with_dependencies<CurrentExecutableResolver, BitmapViewerProcessSpawner>(
        &mut self,
        current_executable_resolver: CurrentExecutableResolver,
        bitmap_viewer_process_spawner: BitmapViewerProcessSpawner,
    ) where
        CurrentExecutableResolver: FnOnce() -> Result<PathBuf, DolrusError>,
        BitmapViewerProcessSpawner: FnOnce(&Path, &Path) -> Result<String, DolrusError>,
    {
        let Some(bitmap_file_path) = self.last_bitmap_capture_file_path().map(Path::to_path_buf) else {
            self.last_error_message =
                Some("app-desktop could not open the bitmap viewer because the most recent launch did not publish a bitmap capture.".to_owned());
            return;
        };

        let current_executable_path = match current_executable_resolver() {
            Ok(current_executable_path) => current_executable_path,
            Err(error) => {
                if let Some(last_launch_result) = self.last_launch_result.as_mut() {
                    last_launch_result.bitmap_viewer_open_error_message = Some(error.message().to_owned());
                }
                self.last_error_message = None;
                return;
            }
        };

        match bitmap_viewer_process_spawner(&current_executable_path, &bitmap_file_path) {
            Ok(_viewer_command_line) => {
                if let Some(last_launch_result) = self.last_launch_result.as_mut() {
                    last_launch_result.bitmap_viewer_open_error_message = None;
                }
                self.last_error_message = None;
            }
            Err(error) => {
                if let Some(last_launch_result) = self.last_launch_result.as_mut() {
                    last_launch_result.bitmap_viewer_open_error_message = Some(error.message().to_owned());
                }
                self.last_error_message = None;
            }
        }
    }

    pub fn poll_pending_launch_result(
        &mut self,
        context: &egui::Context,
    ) {
        let Some(pending_launch_receiver) = self.pending_launch_receiver.as_ref() else {
            return;
        };

        match pending_launch_receiver.try_recv() {
            Ok(Ok(launch_result)) => {
                self.last_error_message = None;
                self.last_launch_failure = None;
                self.last_launch_result = Some(launch_result);
                self.pending_launch_receiver = None;
                self.texture = None;
                self.persist_current_state_or_record_error();
                context.request_repaint();
            }
            Ok(Err(error)) => {
                self.pending_launch_receiver = None;
                self.record_failed_launch_attempt(error.message().to_owned(), self.last_attempted_launch_plan.clone());
                context.request_repaint();
            }
            Err(TryRecvError::Empty) => {
                context.request_repaint_after(Duration::from_millis(50));
            }
            Err(TryRecvError::Disconnected) => {
                self.pending_launch_receiver = None;
                self.record_failed_launch_attempt(
                    "The native main window lost its background GBA launch worker.".to_owned(),
                    self.last_attempted_launch_plan.clone(),
                );
                context.request_repaint();
            }
        }
    }

    pub fn poll_pending_browse_catalog_metadata(
        &mut self,
        context: &egui::Context,
    ) {
        let Some(pending_browse_catalog_metadata_receiver) = self.pending_browse_catalog_metadata_receiver.as_ref() else {
            return;
        };

        match pending_browse_catalog_metadata_receiver.try_recv() {
            Ok(Ok(browse_catalog)) => {
                self.browse_catalog = browse_catalog;
                retain_selected_repo_rom_file_paths_in_catalog(&mut self.selected_repo_rom_file_paths, &self.browse_catalog);
                self.refresh_active_staged_selection_source();
                self.pending_browse_catalog_metadata_receiver = None;
                self.persist_current_state_or_record_error();
                context.request_repaint();
            }
            Ok(Err(error)) => {
                log::warn!(
                    "app-desktop could not enrich repo GBA browse metadata in the background from '{}': {}",
                    self.working_directory.display(),
                    error
                );
                self.pending_browse_catalog_metadata_receiver = None;
                context.request_repaint();
            }
            Err(TryRecvError::Empty) => {
                context.request_repaint_after(Duration::from_millis(50));
            }
            Err(TryRecvError::Disconnected) => {
                log::warn!(
                    "app-desktop lost its background repo GBA browse metadata worker from '{}'",
                    self.working_directory.display()
                );
                self.pending_browse_catalog_metadata_receiver = None;
                context.request_repaint();
            }
        }
    }

    fn record_failed_launch_attempt(
        &mut self,
        error_message: String,
        attempted_launch_plan: Option<AppDesktopGbaLaunchPlan>,
    ) {
        let attempted_rom_file_paths = attempted_launch_plan
            .as_ref()
            .map(|launch_plan| {
                launch_plan
                    .console_launch_plans()
                    .iter()
                    .map(|console_launch_plan| console_launch_plan.cartridge_rom_file_path().to_path_buf())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        self.last_launch_failure = Some(AppDesktopMainWindowLaunchFailure::new(
            error_message.clone(),
            attempted_rom_file_paths,
            attempted_launch_plan,
        ));
        self.last_error_message = Some(error_message);
        self.persist_current_state_or_record_error();
    }

    fn record_failed_launch_attempt_without_launch_plan(
        &mut self,
        error_message: String,
        attempted_rom_file_paths: Vec<PathBuf>,
    ) {
        self.last_launch_failure = Some(AppDesktopMainWindowLaunchFailure::new(error_message.clone(), attempted_rom_file_paths, None));
        self.last_error_message = Some(error_message);
        self.persist_current_state_or_record_error();
    }

    pub(crate) fn active_staged_selection_summary_line(
        &self,
        active_staged_selection_source: Option<AppDesktopMainWindowStagedSelectionSource>,
    ) -> String {
        match active_staged_selection_source {
            Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection) => "Current game: Game Library.".to_owned(),
            Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles) => "Current game: Picked ROM.".to_owned(),
            None => "Current game: none.".to_owned(),
        }
    }

    pub(crate) fn game_library_empty_state_lines(&self) -> Vec<String> {
        if let Some(unavailable_reason) = self.browse_catalog.unavailable_reason() {
            return vec![
                "Repo GBA library is currently unavailable.".to_owned(),
                unavailable_reason.to_owned(),
                "Use Pick ROM to open one ROM directly, then Refresh Library after the repo library is restored.".to_owned(),
            ];
        }

        vec![
            "No repo GBA ROMs are currently available.".to_owned(),
            "Use Pick ROM to open one ROM outside the game library.".to_owned(),
        ]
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

    pub fn clear_selected_repo_roms(&mut self) {
        self.selected_repo_rom_file_paths.clear();
        self.refresh_active_staged_selection_source();
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    pub fn clear_selected_direct_rom_files(&mut self) {
        self.selected_direct_rom_file_paths.clear();
        self.refresh_active_staged_selection_source();
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    pub fn clear_current_game_selection(&mut self) {
        match self.active_staged_selection_source() {
            Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection) => self.selected_repo_rom_file_paths.clear(),
            Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles) => self.selected_direct_rom_file_paths.clear(),
            None => {
                self.selected_repo_rom_file_paths.clear();
                self.selected_direct_rom_file_paths.clear();
            }
        }

        self.refresh_active_staged_selection_source();
        self.last_error_message = None;
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    pub fn has_repo_selection(&self) -> bool {
        !self.selected_repo_rom_file_paths.is_empty()
    }

    pub fn has_direct_selection(&self) -> bool {
        !self.selected_direct_rom_file_paths.is_empty()
    }

    pub fn has_active_selection(&self) -> bool {
        self.active_staged_selection_source().is_some()
    }

    pub(crate) fn active_game_summary_lines(&self) -> Vec<String> {
        match self.active_staged_selection_source() {
            Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection) => {
                let Some(selected_repo_rom_file_path) = self.selected_repo_rom_file_paths.first() else {
                    return vec![
                        "No game selected yet.".to_owned(),
                        "Choose a game from Game Library or use Pick ROM.".to_owned(),
                    ];
                };
                let browse_entry = self
                    .browse_catalog
                    .rom_entries()
                    .iter()
                    .find(|browse_entry| browse_entry.cartridge_rom_file_path() == selected_repo_rom_file_path.as_path());

                let title = browse_entry
                    .map(|browse_entry| browse_entry.browse_title().to_owned())
                    .unwrap_or_else(|| selected_repo_rom_file_path.display().to_string());
                let subtitle = browse_entry
                    .map(|browse_entry| browse_entry.browse_subtitle())
                    .unwrap_or_else(|| selected_repo_rom_file_path.display().to_string());
                let status = browse_entry
                    .map(|browse_entry| browse_entry.browse_status())
                    .unwrap_or_else(|| "Ready to launch.".to_owned());

                vec![format!("Selected game: {title}"), subtitle, status]
            }
            Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles) => {
                let Some(selected_direct_rom_file_path) = self.selected_direct_rom_file_paths.first() else {
                    return vec![
                        "No game selected yet.".to_owned(),
                        "Choose a game from Game Library or use Pick ROM.".to_owned(),
                    ];
                };
                let save_file_path = selected_direct_rom_file_path.with_extension("sav");
                let save_status = if save_file_path.is_file() { "Save present" } else { "Save missing" };

                vec![
                    format!(
                        "Selected ROM: {}",
                        selected_direct_rom_file_path
                            .file_name()
                            .and_then(|file_name| file_name.to_str())
                            .unwrap_or("Unnamed ROM")
                    ),
                    format!("ROM: {}", selected_direct_rom_file_path.display()),
                    format!("Save: {} ({save_status})", save_file_path.display()),
                ]
            }
            None => vec![
                "No game selected yet.".to_owned(),
                "Choose a game from Game Library or use Pick ROM.".to_owned(),
            ],
        }
    }

    pub fn launch_in_progress(&self) -> bool {
        self.background_task_in_progress()
    }

    fn browse_catalog_metadata_enrichment_in_progress(&self) -> bool {
        self.pending_browse_catalog_metadata_receiver.is_some()
    }

    fn background_task_in_progress(&self) -> bool {
        self.pending_launch_receiver.is_some()
    }

    fn start_browse_catalog_metadata_enrichment(&mut self) {
        self.pending_browse_catalog_metadata_receiver = None;

        if !self.browse_catalog_needs_metadata_enrichment() {
            return;
        }

        let working_directory = self.working_directory.clone();
        let (browse_catalog_sender, browse_catalog_receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let browse_catalog = load_gba_game_library_browse_catalog_with_inspection(&working_directory);
            let _ = browse_catalog_sender.send(browse_catalog);
        });
        self.pending_browse_catalog_metadata_receiver = Some(browse_catalog_receiver);
    }

    fn browse_catalog_needs_metadata_enrichment(&self) -> bool {
        self.browse_catalog.unavailable_reason().is_none()
            && self
                .browse_catalog
                .rom_entries()
                .iter()
                .any(|browse_entry| browse_entry.inspection().is_none() && browse_entry.inspection_error_message().is_none())
    }

    fn texture_handle(
        &mut self,
        context: &egui::Context,
    ) -> Option<&TextureHandle> {
        if self.texture.is_none() {
            let bitmap_capture = self
                .last_launch_result
                .as_ref()
                .and_then(|launch_result| launch_result.bitmap_capture.as_ref())?;
            let color_image = ColorImage::from_rgba_unmultiplied([bitmap_capture.width(), bitmap_capture.height()], bitmap_capture.rgba_bytes());
            self.texture = Some(context.load_texture("app-desktop-main-window-bitmap-capture", color_image, egui::TextureOptions::NEAREST));
        }

        self.texture.as_ref()
    }

    pub(crate) fn show_capture_panel_contents(
        &mut self,
        user_interface: &mut egui::Ui,
        context: &egui::Context,
    ) {
        let workspace_theme = AppDesktopWorkspaceTheme::default();
        let Some(texture_handle) = self.texture_handle(context).cloned() else {
            user_interface.add_space(8.0);
            if let Some((html_viewer_output_file_path, html_viewer_open_error_message, open_html_viewer_button_label)) =
                self.current_html_viewer_launch_surface()
            {
                user_interface.label(
                    RichText::new(format!("Current launch published HTML output at '{}'.", html_viewer_output_file_path.display()))
                        .color(workspace_theme.foreground_preview),
                );
                user_interface.add_space(8.0);
                if draw_workspace_action_button(user_interface, open_html_viewer_button_label, true, true).clicked() {
                    self.reopen_last_html_viewer_output_or_record_error();
                    context.request_repaint();
                }
                user_interface.add_space(8.0);
                if let Some(html_viewer_open_error_message) = html_viewer_open_error_message {
                    user_interface.label(RichText::new(format!("Browser open failed: {html_viewer_open_error_message}")).color(workspace_theme.danger));
                } else {
                    user_interface.label(
                        RichText::new("The current output mode is external HTML viewer, so this dock stays text-only.")
                            .color(workspace_theme.foreground_preview),
                    );
                }
                return;
            }
            user_interface.label(RichText::new("No capture published yet.").color(workspace_theme.foreground_preview));
            return;
        };

        let bitmap_capture = &self
            .last_launch_result
            .as_ref()
            .expect("bitmap texture should only exist when a launch result exists")
            .bitmap_capture;
        let bitmap_capture = bitmap_capture
            .as_ref()
            .expect("bitmap texture should only exist when a bitmap capture is loaded");
        let bitmap_width = bitmap_capture.width();
        let bitmap_height = bitmap_capture.height();
        let bitmap_file_path = bitmap_capture.file_path().to_path_buf();
        let bitmap_viewer_open_error_message = self
            .last_launch_result
            .as_ref()
            .and_then(|last_launch_result| last_launch_result.bitmap_viewer_open_error_message.clone());
        let available_size = user_interface.available_size();
        let bitmap_size = fit_bitmap_into_available_space(available_size, bitmap_width, bitmap_height);
        let sized_texture = egui::load::SizedTexture::from_handle(&texture_handle);
        let image = egui::Image::from_texture(sized_texture).fit_to_exact_size(bitmap_size);

        user_interface.vertical(|user_interface| {
            user_interface.horizontal(|user_interface| {
                user_interface.label(RichText::new(format!("{} x {} pixels", bitmap_width, bitmap_height)).color(workspace_theme.foreground_preview));
                user_interface.add_space(user_interface.available_width());
                if draw_workspace_action_button(user_interface, "Open Bitmap Viewer", true, true).clicked() {
                    self.open_last_bitmap_capture_in_native_viewer_or_record_error();
                    context.request_repaint();
                }
            });
            user_interface.label(RichText::new(bitmap_file_path.display().to_string()).color(workspace_theme.foreground_preview));
            if let Some(bitmap_viewer_open_error_message) = bitmap_viewer_open_error_message.as_deref() {
                user_interface.label(RichText::new(format!("Bitmap viewer open failed: {bitmap_viewer_open_error_message}")).color(workspace_theme.danger));
            }
            user_interface.add_space(8.0);

            user_interface.centered_and_justified(|user_interface| {
                user_interface.add(image);
            });
        });
    }

    pub(crate) fn show_launch_plan_contents(
        &mut self,
        user_interface: &mut egui::Ui,
        _context: &egui::Context,
    ) {
        let active_staged_selection_source = self.active_staged_selection_source();
        let workspace_theme = AppDesktopWorkspaceTheme::default();

        egui::ScrollArea::vertical()
            .id_salt("launch_plan")
            .show(user_interface, |user_interface| {
                show_workspace_section_header(
                    user_interface,
                    "Selected Game",
                    "Game Library already drives launch selection. This panel just shows the current launch target.",
                );
                user_interface.add_space(8.0);

                if let Some(error_message) = &self.last_error_message {
                    Frame::new()
                        .fill(user_interface.visuals().faint_bg_color)
                        .stroke(Stroke::new(1.0, workspace_theme.danger))
                        .corner_radius(CornerRadius::ZERO)
                        .inner_margin(Margin::same(10))
                        .show(user_interface, |user_interface| {
                            user_interface.colored_label(workspace_theme.danger, RichText::new(error_message).strong());
                        });
                    user_interface.add_space(8.0);
                }

                user_interface.horizontal_wrapped(|user_interface| {
                    if draw_workspace_action_button(
                        user_interface,
                        "Launch Game",
                        self.has_active_selection() && !self.background_task_in_progress(),
                        true,
                    )
                    .clicked()
                    {
                        self.launch_active_staged_selection();
                    }

                    if draw_workspace_action_button(
                        user_interface,
                        "Clear Game",
                        self.has_active_selection() && !self.background_task_in_progress(),
                        false,
                    )
                    .clicked()
                    {
                        self.clear_current_game_selection();
                    }
                });
                user_interface.add_space(12.0);
                show_main_window_selection_summary(user_interface, &self.active_game_summary_lines());
                user_interface.add_space(12.0);
                show_workspace_section_header(
                    user_interface,
                    "Launch Surface",
                    "Desktop launches keep a bitmap in Screen and also publish an HTML artifact for browser inspection.",
                );
                user_interface.add_space(8.0);
                self.show_gba_render_output_controls(user_interface);
                user_interface.add_space(12.0);
                show_workspace_section_header(
                    user_interface,
                    "Startup",
                    "Choose whether launches keep the default skip-BIOS startup path or opt into game_library/gba_bios.bin when it exists.",
                );
                user_interface.add_space(8.0);
                self.show_gba_startup_controls(user_interface);
                user_interface.add_space(8.0);
                let source_label = match active_staged_selection_source {
                    Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection) => "Repo launches come directly from the Game Library list.",
                    Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles) => {
                        "Picked ROM launches come directly from the Pick ROM action in Game Library."
                    }
                    None => "Select a game before launching.",
                };
                user_interface.label(RichText::new(source_label).color(workspace_theme.foreground));
            });
    }

    fn show_gba_render_output_controls(
        &mut self,
        user_interface: &mut egui::Ui,
    ) {
        let workspace_theme = AppDesktopWorkspaceTheme::default();

        for detail_line in self.gba_render_output_detail_lines() {
            user_interface.label(RichText::new(detail_line).color(workspace_theme.foreground_preview));
        }
    }

    fn show_gba_startup_controls(
        &mut self,
        user_interface: &mut egui::Ui,
    ) {
        let workspace_theme = AppDesktopWorkspaceTheme::default();
        let use_repo_gba_bios = self.use_repo_gba_bios();

        user_interface.horizontal_wrapped(|user_interface| {
            if draw_workspace_action_button(user_interface, Self::GBA_STARTUP_SKIP_BIOS_LABEL, true, !use_repo_gba_bios).clicked() {
                self.set_use_repo_gba_bios(false);
            }

            if draw_workspace_action_button(user_interface, Self::GBA_STARTUP_REPO_BIOS_LABEL, true, use_repo_gba_bios).clicked() {
                self.set_use_repo_gba_bios(true);
            }
        });
        user_interface.add_space(8.0);

        for detail_line in self.gba_startup_detail_lines() {
            user_interface.label(RichText::new(detail_line).color(workspace_theme.foreground_preview));
        }
    }

    fn gba_render_output_detail_lines(&self) -> [String; 2] {
        [
            "Current mode: HTML viewer + bitmap capture.".to_owned(),
            "Launching a game keeps the visible result docked in Screen and also publishes a reopenable HTML artifact and BMP capture.".to_owned(),
        ]
    }

    fn gba_startup_detail_lines(&self) -> [String; 2] {
        match self.use_repo_gba_bios() {
            true => [
                "Current startup: repo BIOS when available.".to_owned(),
                "Launches use game_library/gba_bios.bin when it exists; otherwise they fall back to the default skip-BIOS startup path.".to_owned(),
            ],
            false => [
                "Current startup: skip BIOS.".to_owned(),
                "Launches keep the faster default startup path and ignore game_library/gba_bios.bin until repo BIOS is explicitly enabled.".to_owned(),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::AppDesktopMainWindowState;
    use super::app_desktop_main_window_persistence_gba_only::{
        AppDesktopMainWindowPersistedState, load_persisted_main_window_state, save_persisted_main_window_state,
    };
    use crate::AppDesktopGbaRenderOutputKind;
    use crate::load_gba_game_library_browse_catalog;

    #[test]
    fn new_starts_background_repo_metadata_enrichment_for_deferred_entries() {
        let temporary_repository_root = create_temporary_repository_layout("main-window-starts-background-metadata");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let rom_file_path = gba_game_library_directory.join("Metroid Fusion.gba");

        fs::write(&rom_file_path, build_test_gba_rom_bytes_with_save_signature(b"FLASH1M_V")).unwrap();

        let browse_catalog = load_gba_game_library_browse_catalog(&nested_working_directory).unwrap();
        let main_window_state = AppDesktopMainWindowState::new(nested_working_directory, browse_catalog);

        assert!(main_window_state.browse_catalog_metadata_enrichment_in_progress());

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn new_defaults_to_combined_html_and_bitmap_output() {
        let temporary_repository_root = create_temporary_repository_layout("main-window-default-render-output");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let browse_catalog = load_gba_game_library_browse_catalog(&nested_working_directory).unwrap();

        let main_window_state = AppDesktopMainWindowState::new(nested_working_directory, browse_catalog);

        assert_eq!(
            main_window_state.preferred_render_output_kind(),
            AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn new_migrates_persisted_bitmap_default_to_combined_output() {
        let temporary_repository_root = create_temporary_repository_layout("main-window-migrate-render-output");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let state_file_path = temporary_repository_root
            .join("dolrus")
            .join("target")
            .join("app-desktop-main-window-state.json");
        let browse_catalog = load_gba_game_library_browse_catalog(&nested_working_directory).unwrap();

        save_persisted_main_window_state(
            &state_file_path,
            &AppDesktopMainWindowPersistedState {
                preferred_render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
                ..AppDesktopMainWindowPersistedState::default()
            },
        )
        .unwrap();

        let main_window_state = AppDesktopMainWindowState::new(nested_working_directory, browse_catalog);
        let persisted_state = load_persisted_main_window_state(&state_file_path).unwrap();

        assert_eq!(
            main_window_state.preferred_render_output_kind(),
            AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture
        );
        assert_eq!(persisted_state, None);

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn set_use_repo_gba_bios_updates_launch_plan_building_and_persists_the_choice() {
        let temporary_repository_root = create_temporary_repository_layout("main-window-set-use-repo-gba-bios");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
        let state_file_path = temporary_repository_root
            .join("dolrus")
            .join("target")
            .join("app-desktop-main-window-state.json");
        let browse_catalog = load_gba_game_library_browse_catalog(&nested_working_directory).unwrap();

        fs::write(&rom_file_path, build_test_gba_rom_bytes_with_save_signature(b"FLASH1M_V")).unwrap();

        let mut main_window_state = AppDesktopMainWindowState::new(nested_working_directory, browse_catalog);
        main_window_state.last_copied_command_label = Some("desktop-selection");
        main_window_state.set_use_repo_gba_bios(true);

        let launch_plan = main_window_state
            .build_launch_plan_for_selected_rom_file_paths(&[rom_file_path])
            .unwrap();
        let persisted_state = load_persisted_main_window_state(&state_file_path)
            .unwrap()
            .unwrap();

        assert!(main_window_state.use_repo_gba_bios());
        assert_eq!(main_window_state.last_copied_command_label, None);
        assert_eq!(
            launch_plan.console_launch_plans()[0].bios_file_path(),
            Some(
                temporary_repository_root
                    .join("game_library")
                    .join("gba_bios.bin")
                    .as_path()
            )
        );
        assert!(persisted_state.use_repo_gba_bios);
        assert_eq!(main_window_state.last_error_message, None);

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root = std::env::temp_dir().join(format!("dolrus-app-desktop-main-window-{test_name}-{}-{unique_suffix}", std::process::id()));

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

    fn build_test_gba_rom_bytes_with_save_signature(save_signature: &[u8]) -> Vec<u8> {
        let mut rom_bytes = vec![0xFF; 0x0002_0000];

        rom_bytes[0x0000..0x0004].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());
        rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
        rom_bytes[0x00AC..0x00B0].copy_from_slice(b"ABCE");
        rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
        rom_bytes[0x00B2] = 0x96;
        rom_bytes[0x00BC] = 3;
        rom_bytes[0x00BD] = compute_test_cartridge_complement_check(&rom_bytes);
        if !save_signature.is_empty() {
            rom_bytes[0x0100..0x0100 + save_signature.len()].copy_from_slice(save_signature);
        }

        rom_bytes
    }

    fn compute_test_cartridge_complement_check(rom_bytes: &[u8]) -> u8 {
        let header_sum = rom_bytes[0x00A0..=0x00BC]
            .iter()
            .fold(0u8, |running_sum, byte_value| running_sum.wrapping_add(*byte_value));

        0u8.wrapping_sub(header_sum).wrapping_sub(0x19)
    }
}
