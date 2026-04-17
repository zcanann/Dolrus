#[path = "app_desktop_main_window/app_desktop_main_window_command_preview.rs"]
mod app_desktop_main_window_command_preview;
#[path = "app_desktop_main_window/app_desktop_main_window_gc_wii_artifact_open.rs"]
mod app_desktop_main_window_gc_wii_artifact_open;
#[path = "app_desktop_main_window/app_desktop_main_window_gc_wii_diagnostics_execution.rs"]
mod app_desktop_main_window_gc_wii_diagnostics_execution;
#[path = "app_desktop_main_window/app_desktop_main_window_gc_wii_diagnostics_selection.rs"]
mod app_desktop_main_window_gc_wii_diagnostics_selection;
#[path = "app_desktop_main_window/app_desktop_main_window_launch_execution.rs"]
mod app_desktop_main_window_launch_execution;
#[path = "app_desktop_main_window/app_desktop_main_window_persistence.rs"]
mod app_desktop_main_window_persistence;
#[path = "app_desktop_main_window/app_desktop_main_window_selection_state.rs"]
mod app_desktop_main_window_selection_state;
#[cfg(test)]
#[path = "app_desktop_main_window/app_desktop_main_window_tests.rs"]
mod app_desktop_main_window_tests;
#[path = "app_desktop_main_window/app_desktop_main_window_workspace_theme.rs"]
mod app_desktop_main_window_workspace_theme;
#[path = "app_desktop_main_window/app_desktop_main_window_workspace_widgets.rs"]
mod app_desktop_main_window_workspace_widgets;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use common_errors::DolrusError;
use eframe::egui::{
    self, Align, Color32, ColorImage, CornerRadius, Frame, Id, Layout, Margin, Rect, Response, RichText, Sense, Stroke, TextureHandle, UiBuilder, pos2, vec2,
};
use platform_browser_launch::{open_html_viewer_file_path_in_default_browser, open_path_in_default_application};
use platform_file_dialog::{pick_gamecube_ipl_file_path, pick_gba_rom_file_paths, pick_gc_wii_disc_file_path};

use self::app_desktop_main_window_command_preview::{
    AppDesktopMainWindowCommandLine, build_main_window_command_lines, show_active_main_window_command_preview_section, show_main_window_command_line,
    show_main_window_selection_summary,
};
use self::app_desktop_main_window_gc_wii_artifact_open::{
    AppDesktopMainWindowGcWiiArtifactKind, AppDesktopMainWindowGcWiiOpenTarget, gc_wii_open_target_path, open_gc_wii_target_with_opener,
};
use self::app_desktop_main_window_gc_wii_diagnostics_execution::{
    AppDesktopMainWindowGcWiiDiagnosticsResult, execute_gc_wii_disc_diagnostics_for_native_main_window,
    execute_gc_wii_disc_diagnostics_plan_for_native_main_window, restore_gc_wii_disc_diagnostics_result_from_plan_and_output,
};
use self::app_desktop_main_window_gc_wii_diagnostics_selection::{
    AppDesktopMainWindowGcWiiDiagnosticsSelection, DEFAULT_WII_COMMON_KEY_INDEX, format_gc_wii_capture_address_range, format_gc_wii_capture_limit,
    format_gc_wii_common_key_bytes, format_gc_wii_common_key_indexes, parse_gc_wii_common_key_hex,
};
use self::app_desktop_main_window_launch_execution::{
    AppDesktopMainWindowLaunchResult, execute_gba_launch_plan_for_native_main_window, restore_gba_launch_result_with_bitmap_fallback,
};
use self::app_desktop_main_window_persistence::{
    AppDesktopMainWindowPersistedGcWiiDiagnosticsRecord, AppDesktopMainWindowPersistedLaunchRecord, AppDesktopMainWindowPersistedState,
    build_main_window_state_file_path, load_persisted_main_window_state, save_persisted_main_window_state,
};
use self::app_desktop_main_window_selection_state::{
    AppDesktopMainWindowStagedSelectionSource, build_active_staged_selection_rom_file_paths, build_direct_rom_file_selection_details,
    build_launch_button_label, build_main_window_status_line, plural_suffix, resolve_active_staged_selection_source, retain_existing_direct_rom_file_paths,
    retain_selected_repo_rom_file_paths_in_catalog, should_show_make_active_button,
};
use self::app_desktop_main_window_workspace_theme::AppDesktopWorkspaceTheme;
use self::app_desktop_main_window_workspace_widgets::{
    WorkspaceActionButton, draw_workspace_action_button, draw_workspace_detail_row, draw_workspace_list_row, fit_bitmap_into_available_space,
    show_workspace_section_header,
};
use crate::app_desktop_command_line::build_command_line_from_tokens;
use crate::{
    AppDesktopGbaBrowseCatalog, AppDesktopGbaLaunchPlan, AppDesktopGbaRenderOutputKind, AppDesktopGcWiiDiscDiagnosticsPlan, build_gba_open_bitmap_launch_plan,
    build_gba_open_launch_plan, build_gc_wii_disc_diagnostics_plan, load_gba_game_library_browse_catalog,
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

const GC_WII_ARTIFACT_BUTTON_ORDER: [AppDesktopMainWindowGcWiiArtifactKind; 4] = [
    AppDesktopMainWindowGcWiiArtifactKind::Manifest,
    AppDesktopMainWindowGcWiiArtifactKind::Inspection,
    AppDesktopMainWindowGcWiiArtifactKind::BootState,
    AppDesktopMainWindowGcWiiArtifactKind::MainDolStep,
];

#[derive(Debug, Eq, PartialEq)]
struct AppDesktopMainWindowGcWiiPlanComparisonSummary {
    primary_detail: String,
    secondary_detail: Option<String>,
    trailing_text: String,
    is_ok: bool,
}

pub struct AppDesktopMainWindowState {
    working_directory: PathBuf,
    main_window_state_file_path: Option<PathBuf>,
    browse_catalog: AppDesktopGbaBrowseCatalog,
    selected_repo_rom_file_paths: Vec<PathBuf>,
    selected_direct_rom_file_paths: Vec<PathBuf>,
    gc_wii_diagnostics_selection: AppDesktopMainWindowGcWiiDiagnosticsSelection,
    gc_wii_common_key_input_index: u8,
    gc_wii_common_key_input_hex: String,
    active_staged_selection_source: Option<AppDesktopMainWindowStagedSelectionSource>,
    last_attempted_launch_plan: Option<AppDesktopGbaLaunchPlan>,
    last_launch_result: Option<AppDesktopMainWindowLaunchResult>,
    last_error_message: Option<String>,
    last_gc_wii_error_message: Option<String>,
    last_gc_wii_diagnostics_result: Option<AppDesktopMainWindowGcWiiDiagnosticsResult>,
    last_copied_command_label: Option<&'static str>,
    pending_launch_receiver: Option<Receiver<Result<AppDesktopMainWindowLaunchResult, DolrusError>>>,
    pending_gc_wii_diagnostics_receiver: Option<Receiver<Result<AppDesktopMainWindowGcWiiDiagnosticsResult, DolrusError>>>,
    texture: Option<TextureHandle>,
    preferred_render_output_kind: AppDesktopGbaRenderOutputKind,
    active_left_dock_tab: AppDesktopMainWindowLeftDockTab,
    active_bottom_dock_tab: AppDesktopMainWindowBottomDockTab,
}

impl AppDesktopMainWindowState {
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
            gc_wii_diagnostics_selection: AppDesktopMainWindowGcWiiDiagnosticsSelection::default(),
            gc_wii_common_key_input_index: DEFAULT_WII_COMMON_KEY_INDEX,
            gc_wii_common_key_input_hex: String::new(),
            active_staged_selection_source: None,
            last_attempted_launch_plan: None,
            last_launch_result: None,
            last_error_message: None,
            last_gc_wii_error_message: None,
            last_gc_wii_diagnostics_result: None,
            last_copied_command_label: None,
            pending_launch_receiver: None,
            pending_gc_wii_diagnostics_receiver: None,
            texture: None,
            preferred_render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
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
        self.preferred_render_output_kind = persisted_state.preferred_render_output_kind;
        self.gc_wii_diagnostics_selection =
            AppDesktopMainWindowGcWiiDiagnosticsSelection::from_persisted_selection(persisted_state.gc_wii_diagnostics_selection);
        if let Some(last_successful_launch_record) = persisted_state.last_successful_launch_record {
            self.restore_last_successful_launch_record(last_successful_launch_record);
        }
        if let Some(last_successful_gc_wii_diagnostics_record) = persisted_state.last_successful_gc_wii_diagnostics_record {
            self.restore_last_successful_gc_wii_diagnostics_record(last_successful_gc_wii_diagnostics_record);
        }
    }

    fn build_persisted_state(&self) -> AppDesktopMainWindowPersistedState {
        AppDesktopMainWindowPersistedState {
            selected_repo_rom_file_paths: self.selected_repo_rom_file_paths.clone(),
            selected_direct_rom_file_paths: self.selected_direct_rom_file_paths.clone(),
            active_staged_selection_source: self.active_staged_selection_source(),
            preferred_render_output_kind: self.preferred_render_output_kind,
            gc_wii_diagnostics_selection: self.gc_wii_diagnostics_selection.to_persisted_selection(),
            last_successful_launch_record: self
                .last_launch_result
                .as_ref()
                .map(|last_launch_result| AppDesktopMainWindowPersistedLaunchRecord {
                    launch_plan: last_launch_result.launch_plan.clone(),
                    headless_output: last_launch_result.headless_output.clone(),
                }),
            last_successful_gc_wii_diagnostics_record: self
                .last_gc_wii_diagnostics_result
                .as_ref()
                .map(|last_gc_wii_diagnostics_result| AppDesktopMainWindowPersistedGcWiiDiagnosticsRecord {
                    diagnostics_plan: last_gc_wii_diagnostics_result.diagnostics_plan.clone(),
                    headless_output: last_gc_wii_diagnostics_result.headless_output.clone(),
                }),
        }
    }

    fn restore_last_successful_launch_record(
        &mut self,
        last_successful_launch_record: AppDesktopMainWindowPersistedLaunchRecord,
    ) {
        let persisted_launch_plan = last_successful_launch_record.launch_plan.clone();
        match restore_gba_launch_result_with_bitmap_fallback(
            &self.working_directory,
            last_successful_launch_record.launch_plan,
            last_successful_launch_record.headless_output,
        ) {
            Ok(restored_launch_result) => {
                self.last_attempted_launch_plan = Some(restored_launch_result.launch_plan.clone());
                self.last_error_message = None;
                self.last_launch_result = Some(restored_launch_result);
            }
            Err(error) => {
                self.last_attempted_launch_plan = Some(persisted_launch_plan);
                self.last_launch_result = None;
                self.last_error_message = Some(format!(
                    "app-desktop could not restore the last successful native GBA launch: {}",
                    error.message()
                ));
            }
        }
    }

    fn restore_last_successful_gc_wii_diagnostics_record(
        &mut self,
        last_successful_gc_wii_diagnostics_record: AppDesktopMainWindowPersistedGcWiiDiagnosticsRecord,
    ) {
        match restore_gc_wii_disc_diagnostics_result_from_plan_and_output(
            last_successful_gc_wii_diagnostics_record.diagnostics_plan,
            last_successful_gc_wii_diagnostics_record.headless_output,
        ) {
            Ok(restored_gc_wii_diagnostics_result) => {
                self.last_gc_wii_error_message = None;
                self.last_gc_wii_diagnostics_result = Some(restored_gc_wii_diagnostics_result);
            }
            Err(error) => {
                self.last_gc_wii_diagnostics_result = None;
                self.last_gc_wii_error_message = Some(format!(
                    "app-desktop could not restore the last successful GC/Wii diagnostics run: {}",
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

    pub fn refresh_browse_catalog_or_record_error(&mut self) {
        if let Err(error) = self.refresh_browse_catalog() {
            self.last_error_message = Some(error.message().to_owned());
        }
    }

    pub fn launch_selected_repo_roms(&mut self) {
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

    pub fn pick_direct_rom_file_selection(&mut self) {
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

    pub fn pick_gc_wii_disc_file_selection(&mut self) {
        match pick_gc_wii_disc_file_path(&self.working_directory) {
            Ok(Some(selected_disc_file_path)) => {
                self.set_selected_gc_wii_disc_file_path(selected_disc_file_path);
            }
            Ok(None) => {}
            Err(error) => self.last_gc_wii_error_message = Some(error.message().to_owned()),
        }
    }

    pub fn pick_gamecube_ipl_file_selection(&mut self) {
        match pick_gamecube_ipl_file_path(&self.working_directory) {
            Ok(Some(selected_gamecube_ipl_file_path)) => {
                self.set_selected_gamecube_ipl_file_path(selected_gamecube_ipl_file_path);
            }
            Ok(None) => {}
            Err(error) => self.last_gc_wii_error_message = Some(error.message().to_owned()),
        }
    }

    pub fn clear_selected_gc_wii_disc_file(&mut self) {
        self.gc_wii_diagnostics_selection
            .clear_selected_disc_file_path();
        self.last_gc_wii_error_message = None;
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    pub fn clear_selected_gamecube_ipl_file(&mut self) {
        self.gc_wii_diagnostics_selection
            .clear_selected_gamecube_ipl_file_path();
        self.last_gc_wii_error_message = None;
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    fn set_selected_gc_wii_disc_file_path(
        &mut self,
        selected_disc_file_path: PathBuf,
    ) {
        self.gc_wii_diagnostics_selection
            .set_selected_disc_file_path(selected_disc_file_path);
        self.last_gc_wii_error_message = None;
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    fn set_selected_gamecube_ipl_file_path(
        &mut self,
        selected_gamecube_ipl_file_path: PathBuf,
    ) {
        self.gc_wii_diagnostics_selection
            .set_selected_gamecube_ipl_file_path(selected_gamecube_ipl_file_path);
        self.last_gc_wii_error_message = None;
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    fn set_gc_wii_main_dol_instruction_count(
        &mut self,
        main_dol_instruction_count: u64,
    ) {
        if !self
            .gc_wii_diagnostics_selection
            .set_main_dol_instruction_count(main_dol_instruction_count)
        {
            return;
        }

        self.last_gc_wii_error_message = None;
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    fn set_gc_wii_main_dol_trace_instruction_count(
        &mut self,
        main_dol_trace_instruction_count: u64,
    ) {
        if !self
            .gc_wii_diagnostics_selection
            .set_main_dol_trace_instruction_count(main_dol_trace_instruction_count)
        {
            return;
        }

        self.last_gc_wii_error_message = None;
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    fn set_gc_wii_maximum_apploader_callback_instruction_count(
        &mut self,
        maximum_apploader_callback_instruction_count: u64,
    ) {
        if !self
            .gc_wii_diagnostics_selection
            .set_maximum_apploader_callback_instruction_count(maximum_apploader_callback_instruction_count)
        {
            return;
        }

        self.last_gc_wii_error_message = None;
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    fn set_gc_wii_main_dol_read_capture_limit(
        &mut self,
        main_dol_read_capture_limit: u64,
    ) {
        if !self
            .gc_wii_diagnostics_selection
            .set_main_dol_read_capture_limit(main_dol_read_capture_limit)
        {
            return;
        }

        self.last_gc_wii_error_message = None;
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    fn set_gc_wii_main_dol_write_capture_limit(
        &mut self,
        main_dol_write_capture_limit: u64,
    ) {
        if !self
            .gc_wii_diagnostics_selection
            .set_main_dol_write_capture_limit(main_dol_write_capture_limit)
        {
            return;
        }

        self.last_gc_wii_error_message = None;
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    fn enable_gc_wii_main_dol_capture_address_range(&mut self) {
        if !self
            .gc_wii_diagnostics_selection
            .enable_main_dol_capture_address_range()
        {
            return;
        }

        self.last_gc_wii_error_message = None;
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    fn disable_gc_wii_main_dol_capture_address_range(&mut self) {
        if !self
            .gc_wii_diagnostics_selection
            .disable_main_dol_capture_address_range()
        {
            return;
        }

        self.last_gc_wii_error_message = None;
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    fn set_gc_wii_main_dol_capture_address_range_start(
        &mut self,
        start_address: u32,
    ) {
        if !self
            .gc_wii_diagnostics_selection
            .set_main_dol_capture_address_range_start(start_address)
        {
            return;
        }

        self.last_gc_wii_error_message = None;
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    fn set_gc_wii_main_dol_capture_address_range_end_exclusive(
        &mut self,
        end_address_exclusive: u32,
    ) {
        if !self
            .gc_wii_diagnostics_selection
            .set_main_dol_capture_address_range_end_exclusive(end_address_exclusive)
        {
            return;
        }

        self.last_gc_wii_error_message = None;
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    fn add_or_update_gc_wii_common_key_from_input(&mut self) {
        let common_key_bytes = match parse_gc_wii_common_key_hex(&self.gc_wii_common_key_input_hex) {
            Ok(common_key_bytes) => common_key_bytes,
            Err(error) => {
                self.last_gc_wii_error_message = Some(error.message().to_owned());
                return;
            }
        };

        if !self
            .gc_wii_diagnostics_selection
            .set_wii_common_key(self.gc_wii_common_key_input_index, common_key_bytes)
        {
            self.last_gc_wii_error_message = None;
            self.last_copied_command_label = None;
            self.gc_wii_common_key_input_hex = format_gc_wii_common_key_bytes(common_key_bytes);
            return;
        }

        self.gc_wii_common_key_input_hex = format_gc_wii_common_key_bytes(common_key_bytes);
        self.last_gc_wii_error_message = None;
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    fn remove_gc_wii_common_key(
        &mut self,
        common_key_index: u8,
    ) {
        if !self
            .gc_wii_diagnostics_selection
            .remove_wii_common_key(common_key_index)
        {
            return;
        }

        self.last_gc_wii_error_message = None;
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    fn clear_gc_wii_common_keys(&mut self) {
        if !self.gc_wii_diagnostics_selection.clear_wii_common_keys() {
            return;
        }

        self.last_gc_wii_error_message = None;
        self.last_copied_command_label = None;
        self.persist_current_state_or_record_error();
    }

    pub fn launch_selected_gc_wii_disc_diagnostics(&mut self) {
        if self.background_task_in_progress() {
            self.last_gc_wii_error_message = Some("A background desktop task is already running.".to_owned());
            return;
        }

        let Some(diagnostics_options) = self.build_current_gc_wii_diagnostics_options() else {
            self.last_gc_wii_error_message = Some("Pick a GC/Wii disc file before running diagnostics.".to_owned());
            return;
        };

        self.last_gc_wii_error_message = None;
        self.last_copied_command_label = None;

        let working_directory = self.working_directory.clone();
        let (diagnostics_result_sender, diagnostics_result_receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let diagnostics_result = execute_gc_wii_disc_diagnostics_for_native_main_window(&working_directory, diagnostics_options);
            let _ = diagnostics_result_sender.send(diagnostics_result);
        });
        self.pending_gc_wii_diagnostics_receiver = Some(diagnostics_result_receiver);
    }

    pub fn launch_last_gc_wii_diagnostics_again(&mut self) {
        if self.background_task_in_progress() {
            self.last_gc_wii_error_message = Some("A background desktop task is already running.".to_owned());
            return;
        }

        let diagnostics_plan = match self.build_last_gc_wii_diagnostics_plan_for_rerun() {
            Ok(diagnostics_plan) => diagnostics_plan,
            Err(error) => {
                self.last_gc_wii_error_message = Some(error.message().to_owned());
                return;
            }
        };

        self.last_gc_wii_error_message = None;
        self.last_copied_command_label = None;

        let working_directory = self.working_directory.clone();
        let (diagnostics_result_sender, diagnostics_result_receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let diagnostics_result = execute_gc_wii_disc_diagnostics_plan_for_native_main_window(&working_directory, diagnostics_plan);
            let _ = diagnostics_result_sender.send(diagnostics_result);
        });
        self.pending_gc_wii_diagnostics_receiver = Some(diagnostics_result_receiver);
    }

    pub fn launch_selected_direct_rom_files(&mut self) {
        if self.selected_direct_rom_file_paths.is_empty() {
            self.last_error_message = Some("Pick at least one direct GBA ROM file before launching.".to_owned());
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

    fn set_preferred_render_output_kind(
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
        if self.pending_launch_receiver.is_some() {
            self.last_error_message = Some("A GBA launch is already running in the native main window.".to_owned());
            return;
        }

        let launch_plan = match self.build_launch_plan_for_selected_rom_file_paths(&selected_rom_file_paths) {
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
            let launch_result = execute_gba_launch_plan_for_native_main_window(&working_directory, launch_plan);
            let _ = launch_result_sender.send(launch_result);
        });
        self.pending_launch_receiver = Some(launch_result_receiver);
        self.persist_current_state_or_record_error();
    }

    fn build_current_gc_wii_diagnostics_options(&self) -> Option<crate::AppDesktopGcWiiDiscDiagnosticsOptions> {
        self.gc_wii_diagnostics_selection.build_diagnostics_options()
    }

    fn build_current_gc_wii_diagnostics_plan(&self) -> Option<AppDesktopGcWiiDiscDiagnosticsPlan> {
        self.build_current_gc_wii_diagnostics_options()
            .and_then(|diagnostics_options| build_gc_wii_disc_diagnostics_plan(&self.working_directory, &diagnostics_options).ok())
    }

    fn build_last_gc_wii_diagnostics_plan_for_rerun(&self) -> Result<AppDesktopGcWiiDiscDiagnosticsPlan, DolrusError> {
        self.last_gc_wii_diagnostics_result
            .as_ref()
            .map(|last_gc_wii_diagnostics_result| last_gc_wii_diagnostics_result.diagnostics_plan.clone())
            .ok_or_else(|| DolrusError::new("app-desktop could not rerun the last GC/Wii diagnostics because no successful run is available yet."))
    }

    fn current_gc_wii_diagnostics_selection_matches_last_result(&self) -> bool {
        matches!(
            (self.build_current_gc_wii_diagnostics_plan(), self.last_gc_wii_diagnostics_result.as_ref()),
            (Some(current_diagnostics_plan), Some(last_gc_wii_diagnostics_result))
                if current_diagnostics_plan == last_gc_wii_diagnostics_result.diagnostics_plan
        )
    }

    fn build_current_gc_wii_diagnostics_plan_comparison_summary(&self) -> Option<AppDesktopMainWindowGcWiiPlanComparisonSummary> {
        let last_gc_wii_diagnostics_result = self.last_gc_wii_diagnostics_result.as_ref()?;
        let Some(current_diagnostics_plan) = self.build_current_gc_wii_diagnostics_plan() else {
            return Some(AppDesktopMainWindowGcWiiPlanComparisonSummary {
                primary_detail: "No live GC/Wii selection is staged. Run Again will reuse the latest successful diagnostics plan.".to_owned(),
                secondary_detail: Some(format!(
                    "Last disc: {}",
                    last_gc_wii_diagnostics_result
                        .diagnostics_plan
                        .disc_file_path()
                        .display()
                )),
                trailing_text: "No live selection".to_owned(),
                is_ok: false,
            });
        };

        if current_diagnostics_plan == last_gc_wii_diagnostics_result.diagnostics_plan {
            return Some(AppDesktopMainWindowGcWiiPlanComparisonSummary {
                primary_detail: "Current dock selection matches the latest successful diagnostics plan.".to_owned(),
                secondary_detail: Some("Run, Run Again, and copied commands all target the same disc and bundle settings.".to_owned()),
                trailing_text: "Matches".to_owned(),
                is_ok: true,
            });
        }

        let changed_fields = build_gc_wii_diagnostics_plan_difference_labels(&current_diagnostics_plan, &last_gc_wii_diagnostics_result.diagnostics_plan);
        let changed_field_count = changed_fields.len();
        let changed_field_suffix = if changed_field_count == 1 { "" } else { "s" };

        Some(AppDesktopMainWindowGcWiiPlanComparisonSummary {
            primary_detail: format!(
                "Current dock selection differs from the latest successful diagnostics plan in {changed_field_count} setting{changed_field_suffix}."
            ),
            secondary_detail: Some(format!("Changed: {}.", changed_fields.join(", "))),
            trailing_text: format!("{changed_field_count} changed"),
            is_ok: false,
        })
    }

    fn build_launch_plan_for_selected_rom_file_paths(
        &self,
        selected_rom_file_paths: &[PathBuf],
    ) -> Result<AppDesktopGbaLaunchPlan, DolrusError> {
        match self.preferred_render_output_kind {
            AppDesktopGbaRenderOutputKind::BitmapCapture => build_gba_open_bitmap_launch_plan(&self.working_directory, selected_rom_file_paths, None),
            AppDesktopGbaRenderOutputKind::HtmlViewer => build_gba_open_launch_plan(&self.working_directory, selected_rom_file_paths, None),
        }
    }

    fn last_html_viewer_output_file_path(&self) -> Option<&Path> {
        self.last_launch_result.as_ref().and_then(|last_launch_result| {
            (last_launch_result.launch_plan.render_output_kind() == AppDesktopGbaRenderOutputKind::HtmlViewer)
                .then_some(last_launch_result.launch_plan.render_output_file_path())
        })
    }

    fn reopen_last_html_viewer_output_or_record_error(&mut self) {
        self.reopen_last_html_viewer_output_with_opener(open_html_viewer_file_path_in_default_browser);
    }

    fn open_last_gc_wii_target_or_record_error(
        &mut self,
        open_target: AppDesktopMainWindowGcWiiOpenTarget,
    ) {
        self.open_last_gc_wii_target_with_opener(open_target, open_path_in_default_application);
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

    fn open_last_gc_wii_target_with_opener<PathOpener>(
        &mut self,
        open_target: AppDesktopMainWindowGcWiiOpenTarget,
        path_opener: PathOpener,
    ) where
        PathOpener: FnOnce(&Path, &Path) -> Result<PathBuf, DolrusError>,
    {
        let Some(last_gc_wii_diagnostics_result) = self.last_gc_wii_diagnostics_result.as_ref() else {
            self.last_gc_wii_error_message = Some(format!(
                "app-desktop could not open the GC/Wii diagnostics {} because no successful run is available yet.",
                open_target.label()
            ));
            return;
        };

        match open_gc_wii_target_with_opener(&self.working_directory, last_gc_wii_diagnostics_result, open_target, path_opener) {
            Ok(_opened_target_path) => self.last_gc_wii_error_message = None,
            Err(error) => {
                self.last_gc_wii_error_message = Some(format!(
                    "app-desktop could not open the GC/Wii diagnostics {}: {}",
                    open_target.label(),
                    error.message()
                ));
            }
        }
    }

    pub fn poll_pending_launch_result(
        &mut self,
        context: &egui::Context,
    ) {
        self.poll_pending_gc_wii_diagnostics_result(context);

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

    fn poll_pending_gc_wii_diagnostics_result(
        &mut self,
        context: &egui::Context,
    ) {
        let Some(pending_gc_wii_diagnostics_receiver) = self.pending_gc_wii_diagnostics_receiver.as_ref() else {
            return;
        };

        match pending_gc_wii_diagnostics_receiver.try_recv() {
            Ok(Ok(diagnostics_result)) => {
                self.last_gc_wii_error_message = None;
                self.last_gc_wii_diagnostics_result = Some(diagnostics_result);
                self.pending_gc_wii_diagnostics_receiver = None;
                self.persist_current_state_or_record_error();
                context.request_repaint();
            }
            Ok(Err(error)) => {
                self.pending_gc_wii_diagnostics_receiver = None;
                self.last_gc_wii_error_message = Some(error.message().to_owned());
                context.request_repaint();
            }
            Err(TryRecvError::Empty) => {
                context.request_repaint_after(Duration::from_millis(50));
            }
            Err(TryRecvError::Disconnected) => {
                self.pending_gc_wii_diagnostics_receiver = None;
                self.last_gc_wii_error_message = Some("The native main window lost its background GC/Wii diagnostics worker.".to_owned());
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
        if self.pending_gc_wii_diagnostics_receiver.is_some() {
            return "Running GC/Wii diagnostics through app-headless...".to_owned();
        }

        if let Some(last_gc_wii_error_message) = &self.last_gc_wii_error_message {
            return format!("Last GC/Wii diagnostics error: {last_gc_wii_error_message}");
        }

        build_main_window_status_line(
            self.pending_launch_receiver.is_some(),
            self.last_launch_result.as_ref(),
            self.last_error_message.as_deref(),
        )
    }

    fn open_active_staged_selection_button_label(active_staged_selection_source: Option<AppDesktopMainWindowStagedSelectionSource>) -> &'static str {
        match active_staged_selection_source {
            Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection) => "Launch Game Library Selection",
            Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles) => "Launch Picked Files",
            None => "Launch Current Selection",
        }
    }

    pub(crate) fn active_staged_selection_summary_line(
        &self,
        active_staged_selection_source: Option<AppDesktopMainWindowStagedSelectionSource>,
    ) -> String {
        match active_staged_selection_source {
            Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection) => format!(
                "Current selection: Game Library ({} game{}).",
                self.selected_repo_rom_file_paths.len(),
                plural_suffix(self.selected_repo_rom_file_paths.len()),
            ),
            Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles) => format!(
                "Current selection: Picked Files ({} game{}).",
                self.selected_direct_rom_file_paths.len(),
                plural_suffix(self.selected_direct_rom_file_paths.len()),
            ),
            None => "Current selection: none.".to_owned(),
        }
    }

    pub(crate) fn game_library_empty_state_lines(&self) -> Vec<String> {
        if let Some(unavailable_reason) = self.browse_catalog.unavailable_reason() {
            return vec![
                "Repo GBA library is currently unavailable.".to_owned(),
                unavailable_reason.to_owned(),
                "Use Pick ROM Files for direct ROM opens, then Refresh Library after the repo library is restored.".to_owned(),
            ];
        }

        vec![
            "No repo GBA ROMs are currently available.".to_owned(),
            "Use Pick ROM Files to open ROMs outside the game library.".to_owned(),
        ]
    }

    fn staged_selection_activity_lines(
        &self,
        active_staged_selection_source: Option<AppDesktopMainWindowStagedSelectionSource>,
    ) -> Vec<String> {
        match active_staged_selection_source {
            Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection) => vec![
                format!(
                    "Current selection: Game Library ({} game{}).",
                    self.selected_repo_rom_file_paths.len(),
                    plural_suffix(self.selected_repo_rom_file_paths.len()),
                ),
                "Choose games in Game Library to launch from the repo.".to_owned(),
            ],
            Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles) => vec![
                format!(
                    "Current selection: Picked Files ({} game{}).",
                    self.selected_direct_rom_file_paths.len(),
                    plural_suffix(self.selected_direct_rom_file_paths.len()),
                ),
                "Use Browse For ROM Files to launch a ROM outside the repo library.".to_owned(),
            ],
            None => vec![
                "No game selected yet.".to_owned(),
                "Choose a game from Game Library or Browse For ROM Files.".to_owned(),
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

    pub fn select_all_repo_roms(&mut self) {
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

    pub fn make_repo_selection_active(&mut self) {
        self.make_staged_selection_source_active(AppDesktopMainWindowStagedSelectionSource::RepoSelection);
    }

    pub fn make_direct_selection_active(&mut self) {
        self.make_staged_selection_source_active(AppDesktopMainWindowStagedSelectionSource::PickedFiles);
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

    pub fn launch_in_progress(&self) -> bool {
        self.background_task_in_progress()
    }

    fn background_task_in_progress(&self) -> bool {
        self.pending_launch_receiver.is_some() || self.pending_gc_wii_diagnostics_receiver.is_some()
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
        let launch_in_progress = self.background_task_in_progress();
        let active_selection_is_staged = active_staged_selection_source.is_some();
        let workspace_theme = AppDesktopWorkspaceTheme::default();

        user_interface.horizontal_wrapped(|user_interface| {
            if draw_workspace_action_button(
                user_interface,
                Self::open_active_staged_selection_button_label(active_staged_selection_source),
                !launch_in_progress && active_selection_is_staged,
                true,
            )
            .clicked()
            {
                self.launch_active_staged_selection();
            }

            if draw_workspace_action_button(user_interface, "Refresh Library", !launch_in_progress, false).clicked() {
                if let Err(error) = self.refresh_browse_catalog() {
                    self.last_error_message = Some(error.message().to_owned());
                }
            }

            if draw_workspace_action_button(
                user_interface,
                "Select All",
                !launch_in_progress && !self.browse_catalog.rom_entries().is_empty(),
                false,
            )
            .clicked()
            {
                self.select_all_repo_roms();
            }

            if draw_workspace_action_button(user_interface, "Clear Selection", !launch_in_progress && repo_selection_is_staged, false).clicked() {
                self.clear_selected_repo_roms();
            }

            if draw_workspace_action_button(
                user_interface,
                "Use Game Library",
                !launch_in_progress
                    && should_show_make_active_button(
                        AppDesktopMainWindowStagedSelectionSource::RepoSelection,
                        active_staged_selection_source,
                        repo_selection_is_staged,
                        picked_file_selection_is_staged,
                    ),
                false,
            )
            .clicked()
            {
                self.make_staged_selection_source_active(AppDesktopMainWindowStagedSelectionSource::RepoSelection);
            }

            if draw_workspace_action_button(
                user_interface,
                &build_launch_button_label(AppDesktopMainWindowStagedSelectionSource::RepoSelection, active_staged_selection_source),
                !launch_in_progress && repo_selection_is_staged,
                false,
            )
            .clicked()
            {
                self.launch_selected_repo_roms();
            }

            if draw_workspace_action_button(user_interface, "Pick ROM Files", !launch_in_progress, false).clicked() {
                self.pick_direct_rom_file_selection();
            }

            if draw_workspace_action_button(
                user_interface,
                "Clear Picked Files",
                !launch_in_progress && picked_file_selection_is_staged,
                false,
            )
            .clicked()
            {
                self.clear_selected_direct_rom_files();
            }

            if draw_workspace_action_button(
                user_interface,
                "Use Picked Files",
                !launch_in_progress
                    && should_show_make_active_button(
                        AppDesktopMainWindowStagedSelectionSource::PickedFiles,
                        active_staged_selection_source,
                        repo_selection_is_staged,
                        picked_file_selection_is_staged,
                    ),
                false,
            )
            .clicked()
            {
                self.make_staged_selection_source_active(AppDesktopMainWindowStagedSelectionSource::PickedFiles);
            }

            if draw_workspace_action_button(
                user_interface,
                &build_launch_button_label(AppDesktopMainWindowStagedSelectionSource::PickedFiles, active_staged_selection_source),
                !launch_in_progress && picked_file_selection_is_staged,
                false,
            )
            .clicked()
            {
                self.launch_selected_direct_rom_files();
            }

            if draw_workspace_action_button(
                user_interface,
                "Docked Capture",
                !launch_in_progress,
                self.preferred_render_output_kind == AppDesktopGbaRenderOutputKind::BitmapCapture,
            )
            .clicked()
            {
                self.set_preferred_render_output_kind(AppDesktopGbaRenderOutputKind::BitmapCapture);
            }

            if draw_workspace_action_button(
                user_interface,
                "HTML Viewer",
                !launch_in_progress,
                self.preferred_render_output_kind == AppDesktopGbaRenderOutputKind::HtmlViewer,
            )
            .clicked()
            {
                self.set_preferred_render_output_kind(AppDesktopGbaRenderOutputKind::HtmlViewer);
            }
        });

        user_interface.small(RichText::new(self.active_staged_selection_summary_line(active_staged_selection_source)).color(workspace_theme.foreground));
        user_interface.small(RichText::new(format!("Output mode: {}.", self.preferred_render_output_kind.label())).color(workspace_theme.foreground_preview));
        user_interface.small(RichText::new(self.status_line()).color(workspace_theme.foreground_preview));
    }

    fn show_left_dock_tabs(
        &mut self,
        user_interface: &mut egui::Ui,
    ) {
        user_interface.selectable_value(&mut self.active_left_dock_tab, AppDesktopMainWindowLeftDockTab::GameLibrary, "Game Library");
        user_interface.selectable_value(&mut self.active_left_dock_tab, AppDesktopMainWindowLeftDockTab::StagedSessions, "Selection");
    }

    pub(crate) fn show_game_library_contents(
        &mut self,
        user_interface: &mut egui::Ui,
    ) {
        if self.browse_catalog.rom_entries().is_empty() {
            let workspace_theme = AppDesktopWorkspaceTheme::default();
            for empty_state_line in self.game_library_empty_state_lines() {
                user_interface.label(RichText::new(empty_state_line).color(workspace_theme.foreground_preview));
            }
            return;
        }

        let browse_entries = self.browse_catalog.rom_entries().to_vec();
        egui::ScrollArea::vertical().show(user_interface, |user_interface| {
            user_interface.spacing_mut().item_spacing.y = 4.0;

            for browse_entry in browse_entries {
                let rom_file_path = browse_entry.cartridge_rom_file_path().to_path_buf();
                let selected = self.selected_repo_rom_file_paths.contains(&rom_file_path);
                if draw_workspace_list_row(
                    user_interface,
                    browse_entry.cartridge_rom_file_name(),
                    &browse_entry.browse_subtitle(),
                    &browse_entry.browse_status(),
                    selected,
                    browse_entry.cartridge_save_file_exists(),
                )
                .on_hover_text(browse_entry.browse_hover_details())
                .clicked()
                {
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
        show_workspace_section_header(user_interface, "Game Library Selection", "Games currently selected from the repo library.");
        user_interface.add_space(8.0);

        if self.selected_repo_rom_file_paths.is_empty() {
            user_interface
                .label(RichText::new("No games are currently selected in Game Library.").color(AppDesktopWorkspaceTheme::default().foreground_preview));
        } else {
            let selected_repo_rom_file_paths = self.selected_repo_rom_file_paths.clone();
            let mut removed_repo_rom_file_path = None;

            egui::ScrollArea::vertical().show(user_interface, |user_interface| {
                user_interface.spacing_mut().item_spacing.y = 6.0;

                for rom_file_path in &selected_repo_rom_file_paths {
                    let browse_entry = self
                        .browse_catalog
                        .rom_entries()
                        .iter()
                        .find(|browse_entry| browse_entry.cartridge_rom_file_path() == rom_file_path.as_path());

                    let save_file_path = browse_entry.map(|entry| entry.cartridge_save_file_path().to_path_buf());
                    let save_status = browse_entry
                        .map(|entry| entry.cartridge_save_file_exists())
                        .unwrap_or(false);
                    let display_title = browse_entry
                        .map(|entry| entry.cartridge_rom_file_name().to_owned())
                        .unwrap_or_else(|| rom_file_path.display().to_string());
                    let display_subtitle = browse_entry
                        .map(|entry| entry.browse_subtitle())
                        .unwrap_or_else(|| rom_file_path.display().to_string());
                    let display_trailing_text = browse_entry
                        .map(|entry| entry.browse_status())
                        .unwrap_or_else(|| if save_status { "Save present" } else { "Save missing" }.to_owned());

                    let actions = [WorkspaceActionButton::new("Remove", true, true)];
                    let row_response = draw_workspace_detail_row(
                        user_interface,
                        &display_title,
                        &display_subtitle,
                        save_file_path
                            .as_ref()
                            .map(|path| format!("Save: {}", path.display()))
                            .as_deref(),
                        &display_trailing_text,
                        false,
                        save_status,
                        &actions,
                    );

                    if row_response.button_clicked("Remove") {
                        removed_repo_rom_file_path = Some(rom_file_path.clone());
                    }
                }
            });

            if let Some(removed_repo_rom_file_path) = removed_repo_rom_file_path {
                self.remove_selected_repo_rom_file_path(&removed_repo_rom_file_path);
            }
        }

        user_interface.add_space(12.0);
        show_workspace_section_header(user_interface, "Picked Files", "ROM files chosen outside the repo library.");
        user_interface.add_space(8.0);

        if self.selected_direct_rom_file_paths.is_empty() {
            let workspace_theme = AppDesktopWorkspaceTheme::default();
            user_interface.label(RichText::new("No ROM files have been picked yet.").color(workspace_theme.foreground_preview));
            user_interface.label(RichText::new("Use Browse For ROM Files to choose a ROM outside the game library.").color(workspace_theme.foreground_preview));
            return;
        }

        let mut removed_rom_file_path = None;
        egui::ScrollArea::vertical().show(user_interface, |user_interface| {
            user_interface.spacing_mut().item_spacing.y = 6.0;

            for rom_file_path in &self.selected_direct_rom_file_paths {
                let direct_rom_selection_details = build_direct_rom_file_selection_details(rom_file_path);
                let actions = [WorkspaceActionButton::new("Remove", true, true)];
                let row_response = draw_workspace_detail_row(
                    user_interface,
                    &direct_rom_selection_details.display_title,
                    &direct_rom_selection_details.primary_detail,
                    Some(&direct_rom_selection_details.secondary_detail),
                    &direct_rom_selection_details.trailing_text,
                    false,
                    direct_rom_selection_details.save_file_exists,
                    &actions,
                );

                if row_response.button_clicked("Remove") {
                    removed_rom_file_path = Some(rom_file_path.clone());
                }
            }
        });
        if let Some(removed_rom_file_path) = removed_rom_file_path {
            self.remove_selected_direct_rom_file_path(&removed_rom_file_path);
        }
    }

    pub(crate) fn show_capture_panel_contents(
        &mut self,
        user_interface: &mut egui::Ui,
        context: &egui::Context,
    ) {
        let Some(texture_handle) = self.texture_handle(context).cloned() else {
            let workspace_theme = AppDesktopWorkspaceTheme::default();
            user_interface.add_space(8.0);
            if let Some((html_viewer_output_file_path, html_viewer_open_error_message, open_html_viewer_button_label)) =
                self.last_launch_result.as_ref().and_then(|last_launch_result| {
                    (last_launch_result.launch_plan.render_output_kind() == AppDesktopGbaRenderOutputKind::HtmlViewer).then_some((
                        last_launch_result
                            .launch_plan
                            .render_output_file_path()
                            .to_path_buf(),
                        last_launch_result.html_viewer_open_error_message.clone(),
                        if last_launch_result.opened_html_viewer_file_path.is_some() {
                            "Open Viewer Again"
                        } else {
                            "Open HTML Viewer"
                        },
                    ))
                })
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
        let workspace_theme = AppDesktopWorkspaceTheme::default();

        egui::ScrollArea::vertical().show(user_interface, |user_interface| {
            show_workspace_section_header(
                user_interface,
                "Current Selection",
                &self.active_staged_selection_summary_line(active_staged_selection_source),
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

            show_main_window_selection_summary(user_interface, &self.staged_selection_activity_lines(active_staged_selection_source));

            let rendered_preview_section = show_active_main_window_command_preview_section(
                user_interface,
                context,
                active_staged_selection_source,
                &self.working_directory,
                &self.browse_catalog,
                &self.selected_repo_rom_file_paths,
                &self.selected_direct_rom_file_paths,
                self.preferred_render_output_kind,
                &mut self.last_copied_command_label,
            );

            let command_lines = build_main_window_command_lines(self.last_attempted_launch_plan.as_ref());
            if !command_lines.is_empty() {
                if rendered_preview_section {
                    user_interface.separator();
                }
                show_workspace_section_header(user_interface, "Launch Commands", "Commands for the most recent launch.");
                user_interface.add_space(8.0);
                for command_line in command_lines {
                    show_main_window_command_line(user_interface, context, &command_line, &mut self.last_copied_command_label);
                }
            }

            if let Some(last_copied_command_label) = self.last_copied_command_label {
                user_interface.label(
                    RichText::new(format!("Copied {last_copied_command_label} to the system clipboard."))
                        .color(AppDesktopWorkspaceTheme::default().foreground_preview),
                );
            }
        });
    }

    pub(crate) fn show_launch_output_contents(
        &self,
        user_interface: &mut egui::Ui,
    ) {
        let workspace_theme = AppDesktopWorkspaceTheme::default();
        let message = match (&self.last_launch_result, self.last_attempted_launch_plan.is_some()) {
            (None, false) => Some("No output recorded yet."),
            (None, true) => Some("No output was recorded for the most recent launch."),
            (Some(last_launch_result), _) if last_launch_result.headless_output.is_empty() => Some("The headless bridge completed without stdout output."),
            _ => None,
        };

        let outer_rectangle = user_interface.available_rect_before_wrap();
        let inner_rectangle = outer_rectangle.shrink2(vec2(8.0, 4.0));
        let mut inner_user_interface = user_interface.new_child(
            UiBuilder::new()
                .max_rect(inner_rectangle)
                .layout(Layout::top_down(Align::Min)),
        );
        inner_user_interface.set_clip_rect(inner_rectangle);

        egui::ScrollArea::vertical()
            .id_salt("launch_output")
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(&mut inner_user_interface, |inner_user_interface| {
                if let Some(message) = message {
                    inner_user_interface.label(RichText::new(message).color(workspace_theme.foreground));
                } else if let Some(last_launch_result) = &self.last_launch_result {
                    inner_user_interface.scope(|inner_user_interface| {
                        inner_user_interface.visuals_mut().override_text_color = Some(workspace_theme.foreground);
                        inner_user_interface.monospace(&last_launch_result.headless_output);
                    });
                }
            });
    }

    fn build_gc_wii_diagnostics_command_lines(&self) -> Vec<AppDesktopMainWindowCommandLine> {
        let current_diagnostics_plan = self.build_current_gc_wii_diagnostics_plan();
        let last_successful_diagnostics_plan = self
            .last_gc_wii_diagnostics_result
            .as_ref()
            .map(|last_gc_wii_diagnostics_result| last_gc_wii_diagnostics_result.diagnostics_plan.clone());
        let mut command_lines = Vec::new();

        if let Some(current_diagnostics_plan) = current_diagnostics_plan.as_ref() {
            command_lines.extend(build_gc_wii_diagnostics_command_lines_for_plan(
                current_diagnostics_plan,
                "desktop-current-selection",
                "headless-current-selection",
            ));
        }

        if let Some(last_successful_diagnostics_plan) = last_successful_diagnostics_plan.as_ref() {
            let should_include_last_successful_commands = current_diagnostics_plan
                .as_ref()
                .map_or(true, |current_diagnostics_plan| current_diagnostics_plan != last_successful_diagnostics_plan);
            if should_include_last_successful_commands {
                command_lines.extend(build_gc_wii_diagnostics_command_lines_for_plan(
                    last_successful_diagnostics_plan,
                    "desktop-last-successful",
                    "headless-last-successful",
                ));
            }
        }

        command_lines
    }

    pub(crate) fn show_gc_wii_diagnostics_contents(
        &mut self,
        user_interface: &mut egui::Ui,
        context: &egui::Context,
    ) {
        let background_task_in_progress = self.background_task_in_progress();
        let workspace_theme = AppDesktopWorkspaceTheme::default();

        egui::ScrollArea::vertical().show(user_interface, |user_interface| {
            show_workspace_section_header(
                user_interface,
                "GC/Wii Diagnostics",
                "Run the bundled disc inspection, boot-state capture, and stepped main-DOL diagnostics from the docked desktop workspace.",
            );
            user_interface.add_space(8.0);

            user_interface.horizontal_wrapped(|user_interface| {
                if draw_workspace_action_button(user_interface, "Pick Disc", !background_task_in_progress, true).clicked() {
                    self.pick_gc_wii_disc_file_selection();
                }

                if draw_workspace_action_button(
                    user_interface,
                    "Pick GameCube IPL",
                    !background_task_in_progress && self.gc_wii_diagnostics_selection.selected_disc_file_path().is_some(),
                    false,
                )
                .clicked()
                {
                    self.pick_gamecube_ipl_file_selection();
                }

                if draw_workspace_action_button(
                    user_interface,
                    "Clear Disc",
                    !background_task_in_progress && self.gc_wii_diagnostics_selection.selected_disc_file_path().is_some(),
                    false,
                )
                .clicked()
                {
                    self.clear_selected_gc_wii_disc_file();
                }

                if draw_workspace_action_button(
                    user_interface,
                    "Clear GameCube IPL",
                    !background_task_in_progress && self.gc_wii_diagnostics_selection.selected_gamecube_ipl_file_path().is_some(),
                    false,
                )
                .clicked()
                {
                    self.clear_selected_gamecube_ipl_file();
                }

                if draw_workspace_action_button(
                    user_interface,
                    "Run Diagnostics",
                    !background_task_in_progress && self.gc_wii_diagnostics_selection.selected_disc_file_path().is_some(),
                    false,
                )
                .clicked()
                {
                    self.launch_selected_gc_wii_disc_diagnostics();
                    context.request_repaint();
                }
            });

            user_interface.add_space(8.0);

            if let Some(last_gc_wii_error_message) = &self.last_gc_wii_error_message {
                Frame::new()
                    .fill(user_interface.visuals().faint_bg_color)
                    .stroke(Stroke::new(1.0, workspace_theme.danger))
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(Margin::same(10))
                    .show(user_interface, |user_interface| {
                        user_interface.colored_label(workspace_theme.danger, RichText::new(last_gc_wii_error_message).strong());
                    });
                user_interface.add_space(8.0);
            }

            if let Some(selected_gc_wii_disc_file_path) = self.gc_wii_diagnostics_selection.selected_disc_file_path() {
                let diagnostics_directory_text = self
                    .build_current_gc_wii_diagnostics_plan()
                    .map(|diagnostics_plan| diagnostics_plan.diagnostics_directory_path().display().to_string())
                    .or_else(|| {
                        self.last_gc_wii_diagnostics_result.as_ref().map(|diagnostics_result| {
                            diagnostics_result
                                .diagnostics_plan
                                .diagnostics_directory_path()
                                .display()
                                .to_string()
                        })
                    })
                    .unwrap_or_else(|| "<unavailable>".to_owned());
                let selection_trailing_text = if self.pending_gc_wii_diagnostics_receiver.is_some() {
                    "Running"
                } else if self.current_gc_wii_diagnostics_selection_matches_last_result() {
                    "Ready"
                } else {
                    "Selected"
                };
                let row_response = draw_workspace_detail_row(
                    user_interface,
                    &selected_gc_wii_disc_file_path
                        .file_name()
                        .and_then(|file_name| file_name.to_str())
                        .unwrap_or("Selected Disc")
                        .to_owned(),
                    &format!("Disc: {}", selected_gc_wii_disc_file_path.display()),
                    Some(&format!("Diagnostics Directory: {diagnostics_directory_text}")),
                    selection_trailing_text,
                    false,
                    self.last_gc_wii_error_message.is_none(),
                    &[
                        WorkspaceActionButton::new("Run", !background_task_in_progress, false),
                        WorkspaceActionButton::new("Clear", !background_task_in_progress, false),
                    ],
                );

                if row_response.button_clicked("Run") {
                    self.launch_selected_gc_wii_disc_diagnostics();
                    context.request_repaint();
                }
                if row_response.button_clicked("Clear") {
                    self.clear_selected_gc_wii_disc_file();
                }

                user_interface.add_space(8.0);
                if let Some(selected_gamecube_ipl_file_path) = self.gc_wii_diagnostics_selection.selected_gamecube_ipl_file_path() {
                    let ipl_title = selected_gamecube_ipl_file_path
                        .file_name()
                        .and_then(|file_name| file_name.to_str())
                        .unwrap_or("GameCube IPL")
                        .to_owned();
                    let ipl_trailing_text = if self.current_gc_wii_diagnostics_selection_matches_last_result() {
                        "Included"
                    } else {
                        "Optional"
                    };
                    let row_response = draw_workspace_detail_row(
                        user_interface,
                        &ipl_title,
                        &format!("GameCube IPL: {}", selected_gamecube_ipl_file_path.display()),
                        Some("Applied when the selected disc is a GameCube optical image. Wii discs ignore this optional firmware input."),
                        ipl_trailing_text,
                        false,
                        self.last_gc_wii_error_message.is_none(),
                        &[WorkspaceActionButton::new("Clear", !background_task_in_progress, false)],
                    );

                    if row_response.button_clicked("Clear") {
                        self.clear_selected_gamecube_ipl_file();
                    }
                } else {
                    user_interface.label(
                        RichText::new("No GameCube IPL file is selected. Pick GameCube IPL to include optional firmware for GameCube disc boots.")
                            .color(workspace_theme.foreground_preview),
                    );
                }

                user_interface.add_space(8.0);
                Frame::new()
                    .fill(workspace_theme.background_panel)
                    .stroke(Stroke::new(1.0, workspace_theme.background_control_secondary_dark))
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(Margin::same(8))
                    .show(user_interface, |user_interface| {
                        let configured_wii_common_key_indexes = self
                            .gc_wii_diagnostics_selection
                            .wii_common_keys()
                            .iter()
                            .map(|(common_key_index, _)| *common_key_index)
                            .collect::<Vec<_>>();
                        user_interface.horizontal(|user_interface| {
                            user_interface.label(
                                RichText::new("Wii Common Keys")
                                    .strong()
                                    .color(workspace_theme.foreground),
                            );
                            user_interface.add_space(user_interface.available_width());
                            user_interface.label(
                                RichText::new(format!(
                                    "indexes={}",
                                    format_gc_wii_common_key_indexes(&configured_wii_common_key_indexes)
                                ))
                                .color(workspace_theme.foreground),
                            );
                        });
                        user_interface.add_space(6.0);
                        user_interface.label(
                            RichText::new(
                                "Optional partition decryption keys for Wii optical media. Add or replace by key index. GameCube discs ignore these values. Hex accepts 32 digits with optional 0x prefixes or underscores.",
                            )
                            .color(workspace_theme.foreground_preview),
                        );
                        user_interface.add_space(6.0);
                        user_interface.horizontal(|user_interface| {
                            user_interface.label(RichText::new("Index").color(workspace_theme.foreground));
                            let index_response = user_interface.add_enabled(
                                !background_task_in_progress,
                                egui::DragValue::new(&mut self.gc_wii_common_key_input_index)
                                    .range(0..=u8::MAX)
                                    .speed(1.0),
                            );
                            if index_response.changed() {
                                self.last_gc_wii_error_message = None;
                                self.last_copied_command_label = None;
                            }

                            user_interface.add_space(12.0);
                            user_interface.label(RichText::new("Key").color(workspace_theme.foreground));
                            let key_edit_response = user_interface.add_enabled(
                                !background_task_in_progress,
                                egui::TextEdit::singleline(&mut self.gc_wii_common_key_input_hex)
                                    .desired_width(280.0)
                                    .hint_text("42424242424242424242424242424242"),
                            );
                            if key_edit_response.changed() {
                                self.last_gc_wii_error_message = None;
                                self.last_copied_command_label = None;
                            }
                        });
                        user_interface.add_space(6.0);
                        user_interface.horizontal_wrapped(|user_interface| {
                            if draw_workspace_action_button(
                                user_interface,
                                "Add Or Replace Key",
                                !background_task_in_progress,
                                !self.gc_wii_common_key_input_hex.trim().is_empty(),
                            )
                            .clicked()
                            {
                                self.add_or_update_gc_wii_common_key_from_input();
                            }
                            if draw_workspace_action_button(
                                user_interface,
                                "Clear Keys",
                                !background_task_in_progress && !self.gc_wii_diagnostics_selection.wii_common_keys().is_empty(),
                                false,
                            )
                            .clicked()
                            {
                                self.clear_gc_wii_common_keys();
                            }
                        });

                        if self.gc_wii_diagnostics_selection.wii_common_keys().is_empty() {
                            user_interface.add_space(6.0);
                            user_interface.label(
                                RichText::new(
                                    "No Wii common keys are configured yet. Add one here to let the shared diagnostics bundle decrypt Wii partitions without leaving the dock.",
                                )
                                .color(workspace_theme.foreground_preview),
                            );
                        } else {
                            let configured_wii_common_keys = self.gc_wii_diagnostics_selection.wii_common_keys().to_vec();
                            for (common_key_index, common_key_bytes) in configured_wii_common_keys {
                                user_interface.add_space(6.0);
                                let row_response = draw_workspace_detail_row(
                                    user_interface,
                                    &format!("Wii Common Key {common_key_index}"),
                                    &format!("Key: {}", format_gc_wii_common_key_bytes(common_key_bytes)),
                                    Some("Included in the shared GC/Wii diagnostics command line and manifest as an index-only record."),
                                    "Configured",
                                    false,
                                    true,
                                    &[WorkspaceActionButton::new("Remove", !background_task_in_progress, false)],
                                );
                                if row_response.button_clicked("Remove") {
                                    self.remove_gc_wii_common_key(common_key_index);
                                }
                            }
                        }
                    });
                user_interface.add_space(8.0);
                Frame::new()
                    .fill(workspace_theme.background_panel)
                    .stroke(Stroke::new(1.0, workspace_theme.background_control_secondary_dark))
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(Margin::same(8))
                    .show(user_interface, |user_interface| {
                        user_interface.horizontal(|user_interface| {
                            user_interface.label(
                                RichText::new("Apploader Callback Budget")
                                    .strong()
                                    .color(workspace_theme.foreground),
                            );
                            user_interface.add_space(user_interface.available_width());
                            user_interface.label(
                                RichText::new(format!(
                                    "{} instructions",
                                    self.gc_wii_diagnostics_selection.maximum_apploader_callback_instruction_count()
                                ))
                                .color(workspace_theme.foreground),
                            );
                        });
                        user_interface.add_space(6.0);
                        user_interface.label(
                            RichText::new(
                                "Controls the per-callback instruction budget used while the bundled diagnostics run boots through the apploader before the main-DOL handoff.",
                            )
                            .color(workspace_theme.foreground_preview),
                        );
                        user_interface.add_space(6.0);
                        user_interface.horizontal(|user_interface| {
                            user_interface.label(RichText::new("Instruction count").color(workspace_theme.foreground));
                            let mut maximum_apploader_callback_instruction_count =
                                self.gc_wii_diagnostics_selection.maximum_apploader_callback_instruction_count();
                            let response = user_interface.add_enabled(
                                !background_task_in_progress,
                                egui::DragValue::new(&mut maximum_apploader_callback_instruction_count)
                                    .range(0..=u64::MAX)
                                    .speed(1.0),
                            );
                            if response.changed() {
                                self.set_gc_wii_maximum_apploader_callback_instruction_count(
                                    maximum_apploader_callback_instruction_count,
                                );
                            }
                        });
                    });
                user_interface.add_space(8.0);
                Frame::new()
                    .fill(workspace_theme.background_panel)
                    .stroke(Stroke::new(1.0, workspace_theme.background_control_secondary_dark))
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(Margin::same(8))
                    .show(user_interface, |user_interface| {
                        user_interface.horizontal(|user_interface| {
                            user_interface.label(
                                RichText::new("Main-DOL Trace Budget")
                                    .strong()
                                    .color(workspace_theme.foreground),
                            );
                            user_interface.add_space(user_interface.available_width());
                            user_interface.label(
                                RichText::new(format!(
                                    "{} instructions",
                                    self.gc_wii_diagnostics_selection.main_dol_trace_instruction_count()
                                ))
                                .color(workspace_theme.foreground),
                            );
                        });
                        user_interface.add_space(6.0);
                        user_interface.label(
                            RichText::new(
                                "Controls how many main-DOL instructions are recorded into the trace artifact after the apploader handoff. Zero leaves trace capture disabled.",
                            )
                            .color(workspace_theme.foreground_preview),
                        );
                        user_interface.add_space(6.0);
                        user_interface.horizontal(|user_interface| {
                            user_interface.label(RichText::new("Trace instructions").color(workspace_theme.foreground));
                            let mut main_dol_trace_instruction_count =
                                self.gc_wii_diagnostics_selection.main_dol_trace_instruction_count();
                            let response = user_interface.add_enabled(
                                !background_task_in_progress,
                                egui::DragValue::new(&mut main_dol_trace_instruction_count)
                                    .range(0..=u64::MAX)
                                    .speed(1.0),
                            );
                            if response.changed() {
                                self.set_gc_wii_main_dol_trace_instruction_count(main_dol_trace_instruction_count);
                            }
                        });
                    });
                user_interface.add_space(8.0);
                Frame::new()
                    .fill(workspace_theme.background_panel)
                    .stroke(Stroke::new(1.0, workspace_theme.background_control_secondary_dark))
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(Margin::same(8))
                    .show(user_interface, |user_interface| {
                        user_interface.horizontal(|user_interface| {
                            user_interface.label(
                                RichText::new("Apploader Callback Budget")
                                    .strong()
                                    .color(workspace_theme.foreground),
                            );
                            user_interface.add_space(user_interface.available_width());
                            user_interface.label(
                                RichText::new(format!(
                                    "{} instructions",
                                    self.gc_wii_diagnostics_selection.maximum_apploader_callback_instruction_count()
                                ))
                                .color(workspace_theme.foreground),
                            );
                        });
                        user_interface.add_space(6.0);
                        user_interface.label(
                            RichText::new(
                                "Controls the per-callback instruction budget used while the bundled diagnostics run boots through the apploader before the main-DOL handoff.",
                            )
                            .color(workspace_theme.foreground_preview),
                        );
                        user_interface.add_space(6.0);
                        user_interface.horizontal(|user_interface| {
                            user_interface.label(RichText::new("Instruction count").color(workspace_theme.foreground));
                            let mut maximum_apploader_callback_instruction_count =
                                self.gc_wii_diagnostics_selection.maximum_apploader_callback_instruction_count();
                            let response = user_interface.add_enabled(
                                !background_task_in_progress,
                                egui::DragValue::new(&mut maximum_apploader_callback_instruction_count)
                                    .range(0..=u64::MAX)
                                    .speed(1.0),
                            );
                            if response.changed() {
                                self.set_gc_wii_maximum_apploader_callback_instruction_count(
                                    maximum_apploader_callback_instruction_count,
                                );
                            }
                        });
                    });
                user_interface.add_space(8.0);
                Frame::new()
                    .fill(workspace_theme.background_panel)
                    .stroke(Stroke::new(1.0, workspace_theme.background_control_secondary_dark))
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(Margin::same(8))
                    .show(user_interface, |user_interface| {
                        user_interface.horizontal(|user_interface| {
                            user_interface.label(
                                RichText::new("Main-DOL Trace Budget")
                                    .strong()
                                    .color(workspace_theme.foreground),
                            );
                            user_interface.add_space(user_interface.available_width());
                            user_interface.label(
                                RichText::new(format!(
                                    "{} instructions",
                                    self.gc_wii_diagnostics_selection.main_dol_trace_instruction_count()
                                ))
                                .color(workspace_theme.foreground),
                            );
                        });
                        user_interface.add_space(6.0);
                        user_interface.label(
                            RichText::new(
                                "Controls how many main-DOL instructions are recorded into the trace artifact after the apploader handoff. Zero leaves trace capture disabled.",
                            )
                            .color(workspace_theme.foreground_preview),
                        );
                        user_interface.add_space(6.0);
                        user_interface.horizontal(|user_interface| {
                            user_interface.label(RichText::new("Trace instructions").color(workspace_theme.foreground));
                            let mut main_dol_trace_instruction_count =
                                self.gc_wii_diagnostics_selection.main_dol_trace_instruction_count();
                            let response = user_interface.add_enabled(
                                !background_task_in_progress,
                                egui::DragValue::new(&mut main_dol_trace_instruction_count)
                                    .range(0..=u64::MAX)
                                    .speed(1.0),
                            );
                            if response.changed() {
                                self.set_gc_wii_main_dol_trace_instruction_count(main_dol_trace_instruction_count);
                            }
                        });
                    });
                user_interface.add_space(8.0);
                Frame::new()
                    .fill(workspace_theme.background_panel)
                    .stroke(Stroke::new(1.0, workspace_theme.background_control_secondary_dark))
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(Margin::same(8))
                    .show(user_interface, |user_interface| {
                        user_interface.horizontal(|user_interface| {
                            user_interface.label(
                                RichText::new("Main-DOL Instruction Budget")
                                    .strong()
                                    .color(workspace_theme.foreground),
                            );
                            user_interface.add_space(user_interface.available_width());
                            user_interface.label(
                                RichText::new(format!(
                                    "{} instructions",
                                    self.gc_wii_diagnostics_selection.main_dol_instruction_count()
                                ))
                                    .color(workspace_theme.foreground),
                            );
                        });
                        user_interface.add_space(6.0);
                        user_interface.label(
                            RichText::new(
                                "Controls how many main-DOL instructions the bundled diagnostics run executes after the apploader handoff.",
                            )
                            .color(workspace_theme.foreground_preview),
                        );
                        user_interface.add_space(6.0);
                        user_interface.horizontal(|user_interface| {
                            user_interface.label(RichText::new("Instruction count").color(workspace_theme.foreground));
                            let mut main_dol_instruction_count = self.gc_wii_diagnostics_selection.main_dol_instruction_count();
                            let response = user_interface.add_enabled(
                                !background_task_in_progress,
                                egui::DragValue::new(&mut main_dol_instruction_count)
                                    .range(1..=u64::MAX)
                                    .speed(1.0),
                            );
                            if response.changed() {
                                self.set_gc_wii_main_dol_instruction_count(main_dol_instruction_count);
                            }
                        });
                    });
                user_interface.add_space(8.0);
                Frame::new()
                    .fill(workspace_theme.background_panel)
                    .stroke(Stroke::new(1.0, workspace_theme.background_control_secondary_dark))
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(Margin::same(8))
                    .show(user_interface, |user_interface| {
                        user_interface.horizontal(|user_interface| {
                            user_interface.label(
                                RichText::new("Main-DOL Memory Capture Limits")
                                    .strong()
                                    .color(workspace_theme.foreground),
                            );
                            user_interface.add_space(user_interface.available_width());
                            user_interface.label(
                                RichText::new(format!(
                                    "reads={} writes={}",
                                    format_gc_wii_capture_limit(self.gc_wii_diagnostics_selection.main_dol_read_capture_limit()),
                                    format_gc_wii_capture_limit(self.gc_wii_diagnostics_selection.main_dol_write_capture_limit()),
                                ))
                                .color(workspace_theme.foreground),
                            );
                        });
                        user_interface.add_space(6.0);
                        user_interface.label(
                            RichText::new(
                                "Controls how many main-DOL memory reads and writes are captured in the diagnostics bundle. Zero keeps capture unlimited.",
                            )
                            .color(workspace_theme.foreground_preview),
                        );
                        user_interface.add_space(6.0);
                        user_interface.horizontal(|user_interface| {
                            user_interface.label(RichText::new("Read limit").color(workspace_theme.foreground));
                            let mut main_dol_read_capture_limit = self.gc_wii_diagnostics_selection.main_dol_read_capture_limit();
                            let read_limit_response = user_interface.add_enabled(
                                !background_task_in_progress,
                                egui::DragValue::new(&mut main_dol_read_capture_limit)
                                    .range(0..=u64::MAX)
                                    .speed(1.0),
                            );
                            if read_limit_response.changed() {
                                self.set_gc_wii_main_dol_read_capture_limit(main_dol_read_capture_limit);
                            }

                            user_interface.add_space(12.0);
                            user_interface.label(RichText::new("Write limit").color(workspace_theme.foreground));
                            let mut main_dol_write_capture_limit = self.gc_wii_diagnostics_selection.main_dol_write_capture_limit();
                            let write_limit_response = user_interface.add_enabled(
                                !background_task_in_progress,
                                egui::DragValue::new(&mut main_dol_write_capture_limit)
                                    .range(0..=u64::MAX)
                                    .speed(1.0),
                            );
                            if write_limit_response.changed() {
                                self.set_gc_wii_main_dol_write_capture_limit(main_dol_write_capture_limit);
                            }
                        });
                    });
                user_interface.add_space(8.0);
                Frame::new()
                    .fill(workspace_theme.background_panel)
                    .stroke(Stroke::new(1.0, workspace_theme.background_control_secondary_dark))
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(Margin::same(8))
                    .show(user_interface, |user_interface| {
                        user_interface.horizontal(|user_interface| {
                            user_interface.label(
                                RichText::new("Main-DOL Capture Address Range")
                                    .strong()
                                    .color(workspace_theme.foreground),
                            );
                            user_interface.add_space(user_interface.available_width());
                            user_interface.label(
                                RichText::new(format_gc_wii_capture_address_range(
                                    self.gc_wii_diagnostics_selection.main_dol_capture_address_range(),
                                ))
                                .color(workspace_theme.foreground),
                            );
                        });
                        user_interface.add_space(6.0);
                        user_interface.label(
                            RichText::new(
                                "Optionally restricts captured main-DOL memory accesses to a half-open address window. Disable it to keep read and write capture global.",
                            )
                            .color(workspace_theme.foreground_preview),
                        );
                        user_interface.add_space(6.0);
                        let capture_address_range_enabled =
                            self.gc_wii_diagnostics_selection.main_dol_capture_address_range().is_some();
                        let toggle_label = if capture_address_range_enabled {
                            "Disable Range"
                        } else {
                            "Enable Range"
                        };
                        if draw_workspace_action_button(
                            user_interface,
                            toggle_label,
                            !background_task_in_progress,
                            capture_address_range_enabled,
                        )
                        .clicked()
                        {
                            if capture_address_range_enabled {
                                self.disable_gc_wii_main_dol_capture_address_range();
                            } else {
                                self.enable_gc_wii_main_dol_capture_address_range();
                            }
                        }

                        if let Some((start_address, end_address_exclusive)) =
                            self.gc_wii_diagnostics_selection.main_dol_capture_address_range()
                        {
                            user_interface.add_space(6.0);
                            user_interface.horizontal(|user_interface| {
                                user_interface.label(RichText::new("Start").color(workspace_theme.foreground));
                                let mut current_start_address = start_address;
                                let start_response = user_interface.add_enabled(
                                    !background_task_in_progress,
                                    egui::DragValue::new(&mut current_start_address)
                                        .range(0..=u32::MAX - 1)
                                        .speed(1.0)
                                        .hexadecimal(8, false, true),
                                );
                                if start_response.changed() {
                                    self.set_gc_wii_main_dol_capture_address_range_start(current_start_address);
                                }

                                user_interface.add_space(12.0);
                                user_interface.label(RichText::new("End (exclusive)").color(workspace_theme.foreground));
                                let mut current_end_address_exclusive = end_address_exclusive;
                                let end_response = user_interface.add_enabled(
                                    !background_task_in_progress,
                                    egui::DragValue::new(&mut current_end_address_exclusive)
                                        .range(1..=u32::MAX)
                                        .speed(1.0)
                                        .hexadecimal(8, false, true),
                                );
                                if end_response.changed() {
                                    self.set_gc_wii_main_dol_capture_address_range_end_exclusive(current_end_address_exclusive);
                                }
                            });
                        }
                    });
            } else {
                user_interface.label(
                    RichText::new("No GC/Wii disc file is selected yet. Use Pick Disc to choose a GameCube or Wii image.")
                        .color(workspace_theme.foreground_preview),
                );
            }

            if let Some(last_gc_wii_diagnostics_result) = self.last_gc_wii_diagnostics_result.clone() {
                user_interface.add_space(12.0);
                show_workspace_section_header(
                    user_interface,
                    "Latest Result",
                    "Summary fields are loaded back from the shared manifest and bundle artifacts written by the headless diagnostics command.",
                );
                user_interface.add_space(8.0);
                let capture_address_range_text = match (
                    last_gc_wii_diagnostics_result
                        .diagnostics_manifest
                        .main_dol_capture_address_range_start_hex
                        .as_deref(),
                    last_gc_wii_diagnostics_result
                        .diagnostics_manifest
                        .main_dol_capture_address_range_end_exclusive_hex
                        .as_deref(),
                ) {
                    (Some(start_address), Some(end_address_exclusive)) => {
                        format!("[{start_address}, {end_address_exclusive})")
                    }
                    _ => "disabled".to_owned(),
                };
                let common_key_indexes_text = format_gc_wii_common_key_indexes(
                    &last_gc_wii_diagnostics_result
                        .diagnostics_manifest
                        .wii_common_key_indexes,
                );
                let summary_trailing_text = format!(
                    "{} | {} | ap{} | {} instr | tr{} | r{} w{} | {} | keys={}",
                    last_gc_wii_diagnostics_result.diagnostics_summary.boot_program_counter_hex(),
                    last_gc_wii_diagnostics_result.diagnostics_summary.main_dol_stop_reason(),
                    last_gc_wii_diagnostics_result
                        .diagnostics_manifest
                        .maximum_apploader_callback_instruction_count,
                    last_gc_wii_diagnostics_result.diagnostics_manifest.main_dol_instruction_count,
                    last_gc_wii_diagnostics_result.diagnostics_manifest.main_dol_trace_instruction_count,
                    format_gc_wii_capture_limit(last_gc_wii_diagnostics_result.diagnostics_manifest.main_dol_read_capture_limit),
                    format_gc_wii_capture_limit(last_gc_wii_diagnostics_result.diagnostics_manifest.main_dol_write_capture_limit),
                    capture_address_range_text,
                    common_key_indexes_text,
                );
                let latest_result_row = draw_workspace_detail_row(
                    user_interface,
                    &format!(
                        "{} {}",
                        last_gc_wii_diagnostics_result.diagnostics_summary.console_name(),
                        last_gc_wii_diagnostics_result.diagnostics_summary.game_title()
                    ),
                    &format!(
                        "Disc ID: {} | Diagnostics Directory: {}",
                        last_gc_wii_diagnostics_result.diagnostics_summary.disc_id(),
                        last_gc_wii_diagnostics_result
                            .diagnostics_plan
                            .diagnostics_directory_path()
                            .display()
                    ),
                    Some(&format!(
                        "Manifest: {}",
                        gc_wii_open_target_path(
                            &last_gc_wii_diagnostics_result,
                            AppDesktopMainWindowGcWiiOpenTarget::Artifact(AppDesktopMainWindowGcWiiArtifactKind::Manifest),
                        )
                        .display()
                    )),
                    &summary_trailing_text,
                    false,
                    true,
                    &[WorkspaceActionButton::new("Run Again", !background_task_in_progress, false)],
                );
                if latest_result_row.button_clicked("Run Again") {
                    self.launch_last_gc_wii_diagnostics_again();
                    context.request_repaint();
                }
                user_interface.add_space(8.0);
                if let Some(plan_comparison_summary) = self.build_current_gc_wii_diagnostics_plan_comparison_summary() {
                    draw_workspace_detail_row(
                        user_interface,
                        "Current Selection",
                        &plan_comparison_summary.primary_detail,
                        plan_comparison_summary.secondary_detail.as_deref(),
                        &plan_comparison_summary.trailing_text,
                        false,
                        plan_comparison_summary.is_ok,
                        &[],
                    );
                    user_interface.add_space(6.0);
                }
                let diagnostics_directory_target = AppDesktopMainWindowGcWiiOpenTarget::DiagnosticsDirectory;
                let diagnostics_directory_path = gc_wii_open_target_path(&last_gc_wii_diagnostics_result, diagnostics_directory_target);
                let diagnostics_directory_exists = diagnostics_directory_path.is_dir();
                let diagnostics_directory_row = draw_workspace_detail_row(
                    user_interface,
                    "Diagnostics Directory",
                    &format!("Path: {}", diagnostics_directory_path.display()),
                    Some("Open the persisted GC/Wii diagnostics bundle directory in the host file manager."),
                    if diagnostics_directory_exists { "Present" } else { "Missing" },
                    false,
                    diagnostics_directory_exists,
                    &[WorkspaceActionButton::new("Open", diagnostics_directory_exists, false)],
                );
                if diagnostics_directory_row.button_clicked("Open") {
                    self.open_last_gc_wii_target_or_record_error(diagnostics_directory_target);
                }
                user_interface.add_space(6.0);
                for artifact_kind in GC_WII_ARTIFACT_BUTTON_ORDER {
                    let artifact_target = AppDesktopMainWindowGcWiiOpenTarget::Artifact(artifact_kind);
                    let artifact_file_path = gc_wii_open_target_path(&last_gc_wii_diagnostics_result, artifact_target);
                    let artifact_row = draw_workspace_detail_row(
                        user_interface,
                        artifact_kind.button_label(),
                        &format!("Path: {}", artifact_file_path.display()),
                        Some("Open the shared diagnostics JSON file with the default application registered on this host."),
                        if artifact_file_path.is_file() { "Present" } else { "Missing" },
                        false,
                        artifact_file_path.is_file(),
                        &[WorkspaceActionButton::new("Open", artifact_file_path.is_file(), false)],
                    );
                    if artifact_row.button_clicked("Open") {
                        self.open_last_gc_wii_target_or_record_error(artifact_target);
                    }
                    user_interface.add_space(6.0);
                }
            }

            let command_lines = self.build_gc_wii_diagnostics_command_lines();
            if !command_lines.is_empty() {
                user_interface.add_space(12.0);
                show_workspace_section_header(
                    user_interface,
                    "Diagnostics Commands",
                    "Copy-ready commands for the live GC/Wii selection and, when it differs, the latest successful diagnostics bundle.",
                );
                user_interface.add_space(8.0);
                for command_line in &command_lines {
                    show_main_window_command_line(user_interface, context, command_line, &mut self.last_copied_command_label);
                }
            }

            if let Some(last_copied_command_label) = self.last_copied_command_label {
                user_interface.add_space(8.0);
                user_interface.label(
                    RichText::new(format!("Copied {last_copied_command_label} to the system clipboard."))
                        .color(workspace_theme.foreground_preview),
                );
            }

            user_interface.add_space(12.0);
            show_workspace_section_header(
                user_interface,
                "Output",
                "This dock supports the selected disc, an optional GameCube IPL file, Wii common keys, the apploader callback budget, the main-DOL instruction count, the main-DOL trace count, read/write capture limits, and optional capture-address overrides.",
            );
            user_interface.add_space(8.0);

            let output_text = self
                .last_gc_wii_diagnostics_result
                .as_ref()
                .map(|diagnostics_result| diagnostics_result.formatted_output.as_str());
            let output_message = if self.pending_gc_wii_diagnostics_receiver.is_some() {
                Some("Running GC/Wii diagnostics...")
            } else if output_text.is_none() {
                Some("No GC/Wii diagnostics output recorded yet.")
            } else {
                None
            };

            if let Some(output_message) = output_message {
                user_interface.label(RichText::new(output_message).color(workspace_theme.foreground_preview));
            } else if let Some(output_text) = output_text {
                let outer_rectangle = user_interface.available_rect_before_wrap();
                let inner_rectangle = outer_rectangle.shrink2(vec2(8.0, 4.0));
                let mut inner_user_interface = user_interface.new_child(
                    UiBuilder::new()
                        .max_rect(inner_rectangle)
                        .layout(Layout::top_down(Align::Min)),
                );
                inner_user_interface.set_clip_rect(inner_rectangle);

                egui::ScrollArea::vertical()
                    .id_salt("gc_wii_diagnostics_output")
                    .auto_shrink([false, false])
                    .show(&mut inner_user_interface, |inner_user_interface| {
                        inner_user_interface.scope(|inner_user_interface| {
                            inner_user_interface.visuals_mut().override_text_color = Some(workspace_theme.foreground);
                            inner_user_interface.monospace(output_text);
                        });
                    });
            }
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

fn build_gc_wii_diagnostics_plan_difference_labels(
    current_diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
    last_diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
) -> Vec<&'static str> {
    let mut difference_labels = Vec::new();

    if current_diagnostics_plan.disc_file_path() != last_diagnostics_plan.disc_file_path() {
        difference_labels.push("disc");
    }
    if current_diagnostics_plan.diagnostics_directory_path() != last_diagnostics_plan.diagnostics_directory_path() {
        difference_labels.push("diagnostics directory");
    }
    if current_diagnostics_plan.gamecube_ipl_file_path() != last_diagnostics_plan.gamecube_ipl_file_path() {
        difference_labels.push("GameCube IPL");
    }
    if current_diagnostics_plan.maximum_apploader_callback_instruction_count() != last_diagnostics_plan.maximum_apploader_callback_instruction_count() {
        difference_labels.push("apploader limit");
    }
    if current_diagnostics_plan.main_dol_instruction_count() != last_diagnostics_plan.main_dol_instruction_count() {
        difference_labels.push("main-DOL instructions");
    }
    if current_diagnostics_plan.main_dol_trace_instruction_count() != last_diagnostics_plan.main_dol_trace_instruction_count() {
        difference_labels.push("main-DOL trace count");
    }
    if current_diagnostics_plan.main_dol_read_capture_limit() != last_diagnostics_plan.main_dol_read_capture_limit() {
        difference_labels.push("read capture limit");
    }
    if current_diagnostics_plan.main_dol_write_capture_limit() != last_diagnostics_plan.main_dol_write_capture_limit() {
        difference_labels.push("write capture limit");
    }
    if current_diagnostics_plan.main_dol_capture_address_range() != last_diagnostics_plan.main_dol_capture_address_range() {
        difference_labels.push("capture address range");
    }
    if current_diagnostics_plan.wii_common_keys() != last_diagnostics_plan.wii_common_keys() {
        difference_labels.push("Wii common keys");
    }

    difference_labels
}

fn build_gc_wii_diagnostics_command_lines_for_plan(
    diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
    desktop_label: &'static str,
    headless_label: &'static str,
) -> Vec<AppDesktopMainWindowCommandLine> {
    vec![
        AppDesktopMainWindowCommandLine {
            label: desktop_label,
            command_line: build_command_line_from_tokens(
                ["cargo", "run", "-q", "-p", "app-desktop", "--"]
                    .into_iter()
                    .chain(
                        diagnostics_plan
                            .to_headless_command_arguments()
                            .iter()
                            .map(String::as_str),
                    ),
            ),
        },
        AppDesktopMainWindowCommandLine {
            label: headless_label,
            command_line: build_command_line_from_tokens(
                ["cargo", "run", "-q", "-p", "app-headless", "--"]
                    .into_iter()
                    .chain(
                        diagnostics_plan
                            .to_headless_command_arguments()
                            .iter()
                            .map(String::as_str),
                    ),
            ),
        },
    ]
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
