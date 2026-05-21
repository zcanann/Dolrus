use crate::models::desktop::desktop_gba_audio_player::DesktopGbaAudioPlayer;
use crate::models::desktop::desktop_repaint_signal::DesktopRepaintSignal;
use crate::runtime_failure_report::write_live_gba_session_failure_report;
use emulation_gba_machine::GbaMachineStepCollection;
use runtime_gba_session::{RuntimeGbaLinkedSession, RuntimeGbaLinkedSessionPublishedFrame};
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const MIN_LIVE_GBA_SESSION_MACHINE_COUNT: usize = 1;
pub const MAX_LIVE_GBA_SESSION_MACHINE_COUNT: usize = 4;
pub const DEFAULT_LIVE_GBA_SESSION_MACHINE_COUNT: usize = MAX_LIVE_GBA_SESSION_MACHINE_COUNT;
const SUPPORTED_GAME_LIBRARY_FILE_EXTENSIONS: &[&str] = &["gba"];
const DESKTOP_GBA_AUDIO_ENV_VAR: &str = "DOLRUS_DESKTOP_GBA_AUDIO";

#[derive(Clone, Debug, Default)]
pub struct DesktopLaunchOptions {
    pub auto_boot_rom_path: Option<PathBuf>,
    pub live_gba_session_machine_count: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct GameLibraryEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_directory: bool,
    pub is_parent_navigation: bool,
}

#[derive(Clone, Debug)]
pub struct OutputEntry {
    pub message: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DesktopSettings {
    pub game_library_path: String,
    #[serde(default = "default_live_gba_session_machine_count")]
    pub live_gba_session_machine_count: usize,
}

impl Default for DesktopSettings {
    fn default() -> Self {
        Self {
            game_library_path: find_default_game_library_path().display().to_string(),
            live_gba_session_machine_count: DEFAULT_LIVE_GBA_SESSION_MACHINE_COUNT,
        }
    }
}

pub struct DesktopAppState {
    repaint_signal: DesktopRepaintSignal,
    settings: DesktopSettings,
    settings_file_path: PathBuf,
    game_library_entries: Vec<GameLibraryEntry>,
    selected_entry_path: Option<PathBuf>,
    launched_entry_path: Option<PathBuf>,
    gba_session: Option<RuntimeGbaLinkedSession>,
    gba_audio_player: Option<DesktopGbaAudioPlayer>,
    live_gba_session_machine_count_override: Option<usize>,
    output_entries: Vec<OutputEntry>,
    ui_state_serial: u64,
}

impl DesktopAppState {
    pub fn load() -> Self {
        Self::load_with_launch_options(DesktopRepaintSignal::default(), DesktopLaunchOptions::default())
    }

    pub fn load_with_launch_options(
        repaint_signal: DesktopRepaintSignal,
        launch_options: DesktopLaunchOptions,
    ) -> Self {
        let settings_file_path = default_settings_file_path();
        let settings = fs::read_to_string(&settings_file_path)
            .ok()
            .and_then(|json| serde_json::from_str::<DesktopSettings>(&json).ok())
            .unwrap_or_default();
        let mut settings = settings;
        settings.live_gba_session_machine_count = sanitize_live_gba_session_machine_count(settings.live_gba_session_machine_count);

        let mut desktop_app_state = Self {
            repaint_signal,
            settings,
            settings_file_path,
            game_library_entries: Vec::new(),
            selected_entry_path: None,
            launched_entry_path: None,
            gba_session: None,
            gba_audio_player: None,
            live_gba_session_machine_count_override: launch_options
                .live_gba_session_machine_count
                .map(sanitize_live_gba_session_machine_count),
            output_entries: Vec::new(),
            ui_state_serial: 0,
        };

        desktop_app_state.log(format!(
            "Dolrus desktop started. Game library path: {}",
            desktop_app_state.settings.game_library_path
        ));
        desktop_app_state.refresh_game_library();
        if let Some(auto_boot_rom_path) = launch_options.auto_boot_rom_path {
            desktop_app_state.auto_boot_rom_path(auto_boot_rom_path);
        }

        desktop_app_state
    }

    pub fn settings(&self) -> &DesktopSettings {
        &self.settings
    }

    pub fn settings_file_path(&self) -> &Path {
        &self.settings_file_path
    }

    pub fn live_gba_session_machine_count(&self) -> usize {
        self.live_gba_session_machine_count_override
            .unwrap_or(self.settings.live_gba_session_machine_count)
    }

    pub fn game_library_path(&self) -> &str {
        &self.settings.game_library_path
    }

    pub fn ui_state_serial(&self) -> u64 {
        self.ui_state_serial
    }

    pub fn game_library_entries(&self) -> &[GameLibraryEntry] {
        &self.game_library_entries
    }

    pub fn output_entries(&self) -> &[OutputEntry] {
        &self.output_entries
    }

    pub fn selected_entry(&self) -> Option<&GameLibraryEntry> {
        self.selected_entry_path
            .as_ref()
            .and_then(|selected_entry_path| {
                self.game_library_entries
                    .iter()
                    .find(|entry| &entry.path == selected_entry_path)
            })
    }

    pub fn launched_entry(&self) -> Option<&GameLibraryEntry> {
        self.launched_entry_path
            .as_ref()
            .and_then(|launched_entry_path| {
                self.game_library_entries
                    .iter()
                    .find(|entry| &entry.path == launched_entry_path)
            })
    }

    pub fn has_active_gba_session(&self) -> bool {
        self.gba_session.is_some()
    }

    pub fn with_gba_frame_states<ResultValue>(
        &self,
        callback: impl FnOnce(u64, &[Arc<RuntimeGbaLinkedSessionPublishedFrame>]) -> ResultValue,
    ) -> Option<ResultValue> {
        self.gba_session
            .as_ref()
            .and_then(|gba_session| gba_session.with_frame_state(callback))
    }

    pub fn set_game_library_path(
        &mut self,
        game_library_path: String,
    ) {
        self.settings.game_library_path = game_library_path;
        self.bump_ui_state_serial();
    }

    pub fn set_live_gba_session_machine_count(
        &mut self,
        live_gba_session_machine_count: usize,
    ) {
        self.live_gba_session_machine_count_override = None;
        self.settings.live_gba_session_machine_count = sanitize_live_gba_session_machine_count(live_gba_session_machine_count);
        self.bump_ui_state_serial();
    }

    pub fn reset_game_library_path_to_default(&mut self) {
        self.settings.game_library_path = find_default_game_library_path().display().to_string();
        self.log(format!("Reset game library path to {}", self.settings.game_library_path));
    }

    pub fn open_parent_game_library_folder(&mut self) {
        let current_game_library_path = PathBuf::from(self.settings.game_library_path.trim());
        let Some(parent_directory) = current_game_library_path.parent() else {
            self.log(format!(
                "Game library path {} does not have a parent directory.",
                current_game_library_path.display()
            ));
            return;
        };

        self.settings.game_library_path = parent_directory.display().to_string();
        self.save_settings();
        self.refresh_game_library();
        self.log(format!("Opened parent library folder {}", parent_directory.display()));
    }

    pub fn refresh_game_library(&mut self) {
        let configured_path = self.settings.game_library_path.trim();
        let game_library_path = PathBuf::from(configured_path);

        if configured_path.is_empty() {
            self.game_library_entries.clear();
            self.selected_entry_path = None;
            self.log("Game library path is empty.".to_string());
            return;
        }

        match fs::read_dir(&game_library_path) {
            Ok(read_dir) => {
                let mut entries = read_dir
                    .filter_map(|entry| {
                        let entry = entry.ok()?;
                        let metadata = entry.metadata().ok()?;
                        if !metadata.is_dir() && !is_supported_game_library_file(&entry.path()) {
                            return None;
                        }

                        Some(GameLibraryEntry {
                            name: entry.file_name().to_string_lossy().to_string(),
                            path: entry.path(),
                            is_directory: metadata.is_dir(),
                            is_parent_navigation: false,
                        })
                    })
                    .collect::<Vec<_>>();

                entries.sort_by(|left, right| {
                    right
                        .is_directory
                        .cmp(&left.is_directory)
                        .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
                });

                if let Some(parent_directory) = game_library_path.parent() {
                    entries.insert(
                        0,
                        GameLibraryEntry {
                            name: "..".to_string(),
                            path: parent_directory.to_path_buf(),
                            is_directory: true,
                            is_parent_navigation: true,
                        },
                    );
                }

                let selected_entry_path = self.selected_entry_path.clone();
                let launched_entry_path = self.launched_entry_path.clone();
                self.game_library_entries = entries;
                self.selected_entry_path = selected_entry_path.filter(|selected_entry_path| {
                    self.game_library_entries
                        .iter()
                        .any(|entry| &entry.path == selected_entry_path)
                });
                self.launched_entry_path = launched_entry_path.filter(|launched_entry_path| {
                    self.game_library_entries
                        .iter()
                        .any(|entry| &entry.path == launched_entry_path)
                });
                if let Some(gba_session) = &self.gba_session {
                    if self
                        .launched_entry_path
                        .as_ref()
                        .map(|launched_entry_path| launched_entry_path != gba_session.primary_rom_path())
                        .unwrap_or(true)
                    {
                        self.gba_session = None;
                    }
                }

                self.log(format!(
                    "Loaded {} game library entries from {}",
                    self.game_library_entries.len(),
                    game_library_path.display()
                ));
            }
            Err(error) => {
                self.game_library_entries.clear();
                self.selected_entry_path = None;
                self.log(format!("Failed to read game library path {}: {}", game_library_path.display(), error));
            }
        }
    }

    pub fn select_entry(
        &mut self,
        selected_entry_path: Option<PathBuf>,
    ) {
        self.selected_entry_path = selected_entry_path;
        self.bump_ui_state_serial();
    }

    pub fn activate_entry(
        &mut self,
        entry_path: PathBuf,
    ) {
        self.selected_entry_path = Some(entry_path.clone());

        let Some(entry) = self
            .game_library_entries
            .iter()
            .find(|entry| entry.path == entry_path)
            .cloned()
        else {
            self.log("Tried to activate a game library entry that is no longer present.".to_string());
            return;
        };

        if entry.is_directory {
            self.settings.game_library_path = entry.path.display().to_string();
            self.save_settings();
            self.refresh_game_library();
            self.log(format!("Opened library folder {}", entry.path.display()));
        } else {
            self.start_gba_session(entry.path.clone(), entry.name);
        }
    }

    pub fn advance_gba_session(&mut self) {
        let Some(worker_error_message) = self
            .gba_session
            .as_ref()
            .and_then(|gba_session| gba_session.take_error_message())
        else {
            return;
        };

        let rom_path = self
            .gba_session
            .as_ref()
            .map(|gba_session| gba_session.primary_rom_path().display().to_string())
            .unwrap_or_else(|| "<unknown>".to_string());
        self.gba_session = None;
        let crash_report_path = write_live_gba_session_failure_report(&rom_path, &worker_error_message);
        self.log(format!("Live GBA session failed while running {}: {}", rom_path, worker_error_message));
        if let Some(crash_report_path) = crash_report_path {
            self.log(format!("Wrote GBA session failure report to {}", crash_report_path.display()));
        }
    }

    pub fn set_gba_pressed_keys_mask(
        &mut self,
        pressed_keys_mask: u16,
    ) {
        if let Some(gba_session) = &self.gba_session {
            gba_session.set_pressed_keys_mask_for_all(pressed_keys_mask);
        }
    }

    pub fn save_settings(&mut self) {
        match serde_json::to_string_pretty(&self.settings) {
            Ok(json) => {
                if let Err(error) = fs::write(&self.settings_file_path, json) {
                    self.log(format!("Failed to save desktop settings to {}: {}", self.settings_file_path.display(), error));
                }
            }
            Err(error) => {
                self.log(format!("Failed to serialize desktop settings: {}", error));
            }
        }
    }

    pub fn save_settings_and_refresh(&mut self) {
        self.save_settings();
        self.refresh_game_library();
    }

    pub fn log_message(
        &mut self,
        message: impl Into<String>,
    ) {
        self.log(message.into());
    }

    fn log(
        &mut self,
        message: String,
    ) {
        self.output_entries.push(OutputEntry { message });
        self.bump_ui_state_serial();
    }

    fn bump_ui_state_serial(&mut self) {
        self.ui_state_serial = self.ui_state_serial.wrapping_add(1);
    }

    fn auto_boot_rom_path(
        &mut self,
        rom_path: PathBuf,
    ) {
        let rom_path = resolve_launch_path(rom_path);
        if !rom_path.exists() {
            self.log(format!("Auto-boot ROM path does not exist: {}", rom_path.display()));
            return;
        }

        if !rom_path.is_file() {
            self.log(format!("Auto-boot ROM path is not a file: {}", rom_path.display()));
            return;
        }

        self.selected_entry_path = self
            .game_library_entries
            .iter()
            .find(|entry| entry.path == rom_path)
            .map(|entry| entry.path.clone());
        self.log(format!("Auto-boot requested for {}", rom_path.display()));

        let display_name = rom_path
            .file_name()
            .and_then(|file_name| file_name.to_str())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| rom_path.display().to_string());
        self.start_gba_session(rom_path, display_name);
    }

    fn start_gba_session(
        &mut self,
        rom_path: PathBuf,
        display_name: String,
    ) {
        self.launched_entry_path = Some(rom_path.clone());
        self.log(format!("Launch requested for {}", display_name));
        self.gba_audio_player = None;
        let live_gba_session_machine_count = self.live_gba_session_machine_count();

        let audio_player = if desktop_gba_audio_enabled() {
            match DesktopGbaAudioPlayer::new() {
                Ok(audio_player) => {
                    self.log("Desktop audio output is enabled for the live GBA session.".to_string());
                    Some(audio_player)
                }
                Err(error_message) => {
                    self.log(format!("Desktop audio output is unavailable: {error_message}"));
                    None
                }
            }
        } else {
            self.log(format!(
                "Desktop audio output is disabled by {DESKTOP_GBA_AUDIO_ENV_VAR}=0 for the live GBA session."
            ));
            None
        };
        let audio_callback = audio_player.as_ref().map(DesktopGbaAudioPlayer::audio_callback);

        match RuntimeGbaLinkedSession::load_repeated_rom_path_with_step_collection_and_audio_callback(
            &rom_path,
            live_gba_session_machine_count,
            {
                let repaint_signal = self.repaint_signal.clone();
                Arc::new(move || {
                    repaint_signal.request_repaint();
                })
            },
            GbaMachineStepCollection::live_playback_with_refinement(),
            audio_callback,
        ) {
            Ok(gba_session) => {
                self.gba_session = Some(gba_session);
                self.gba_audio_player = audio_player;
                self.log(format!(
                    "Started live {}-GBA linked session for {}",
                    live_gba_session_machine_count, display_name
                ));
            }
            Err(error) => {
                self.gba_session = None;
                self.log(format!("Failed to start a live linked GBA session for {}: {}", display_name, error.message()));
            }
        }
    }
}

const fn default_live_gba_session_machine_count() -> usize {
    DEFAULT_LIVE_GBA_SESSION_MACHINE_COUNT
}

pub const fn sanitize_live_gba_session_machine_count(live_gba_session_machine_count: usize) -> usize {
    if live_gba_session_machine_count < MIN_LIVE_GBA_SESSION_MACHINE_COUNT {
        MIN_LIVE_GBA_SESSION_MACHINE_COUNT
    } else if live_gba_session_machine_count > MAX_LIVE_GBA_SESSION_MACHINE_COUNT {
        MAX_LIVE_GBA_SESSION_MACHINE_COUNT
    } else {
        live_gba_session_machine_count
    }
}

fn desktop_gba_audio_enabled() -> bool {
    !env::var_os(DESKTOP_GBA_AUDIO_ENV_VAR).is_some_and(|value| value == "0")
}

fn default_settings_file_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("desktop_settings.json")
}

fn find_default_game_library_path() -> PathBuf {
    let current_directory = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));

    for ancestor in current_directory.ancestors() {
        let candidate = ancestor.join("game_library");
        if candidate.is_dir() {
            return candidate;
        }
    }

    current_directory.join("game_library")
}

fn resolve_launch_path(launch_path: PathBuf) -> PathBuf {
    if launch_path.is_absolute() {
        launch_path
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(launch_path)
    }
}

fn is_supported_game_library_file(game_path: &Path) -> bool {
    let Some(extension) = game_path.extension().and_then(|extension| extension.to_str()) else {
        return false;
    };

    SUPPORTED_GAME_LIBRARY_FILE_EXTENSIONS
        .iter()
        .any(|supported_extension| extension.eq_ignore_ascii_case(supported_extension))
}

#[cfg(test)]
mod tests {
    use super::{
        DEFAULT_LIVE_GBA_SESSION_MACHINE_COUNT, DesktopAppState, DesktopLaunchOptions, GameLibraryEntry, MAX_LIVE_GBA_SESSION_MACHINE_COUNT,
        MIN_LIVE_GBA_SESSION_MACHINE_COUNT, find_default_game_library_path, is_supported_game_library_file, resolve_launch_path,
    };
    use crate::models::desktop::desktop_repaint_signal::DesktopRepaintSignal;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn default_game_library_path_is_not_empty() {
        assert!(!find_default_game_library_path().as_os_str().is_empty());
    }

    #[test]
    fn desktop_launches_four_machine_sessions_by_default() {
        assert_eq!(DEFAULT_LIVE_GBA_SESSION_MACHINE_COUNT, MAX_LIVE_GBA_SESSION_MACHINE_COUNT);
        assert_eq!(DesktopLaunchOptions::default().live_gba_session_machine_count, None);
    }

    #[test]
    fn desktop_launch_options_can_request_single_machine_isolation_sessions() {
        let desktop_app_state = DesktopAppState::load_with_launch_options(
            DesktopRepaintSignal::default(),
            DesktopLaunchOptions {
                auto_boot_rom_path: None,
                live_gba_session_machine_count: Some(1),
            },
        );

        assert_eq!(desktop_app_state.live_gba_session_machine_count(), 1);
    }

    #[test]
    fn desktop_gba_machine_count_is_limited_to_supported_viewport_count() {
        let mut desktop_app_state = DesktopAppState::load();

        desktop_app_state.set_live_gba_session_machine_count(0);
        assert_eq!(desktop_app_state.live_gba_session_machine_count(), MIN_LIVE_GBA_SESSION_MACHINE_COUNT);

        desktop_app_state.set_live_gba_session_machine_count(MAX_LIVE_GBA_SESSION_MACHINE_COUNT + 1);
        assert_eq!(desktop_app_state.live_gba_session_machine_count(), MAX_LIVE_GBA_SESSION_MACHINE_COUNT);
    }

    #[test]
    fn activate_file_entry_tracks_launched_entry() {
        let mut desktop_app_state = DesktopAppState::load();
        let rom_path = PathBuf::from("C:/roms/test.gba");
        desktop_app_state.game_library_entries = vec![GameLibraryEntry {
            name: "test.gba".to_string(),
            path: rom_path.clone(),
            is_directory: false,
            is_parent_navigation: false,
        }];

        desktop_app_state.activate_entry(rom_path);

        assert_eq!(
            desktop_app_state
                .launched_entry()
                .map(|entry| entry.name.as_str()),
            Some("test.gba")
        );
    }

    #[test]
    fn resolve_launch_path_makes_relative_paths_absolute() {
        let relative_path = PathBuf::from("game_library/gba/test.gba");

        let resolved_path = resolve_launch_path(relative_path.clone());

        assert!(resolved_path.is_absolute());
        assert!(resolved_path.ends_with(relative_path));
    }

    #[test]
    fn load_with_auto_boot_missing_file_logs_failure() {
        let mut desktop_app_state = DesktopAppState::load_with_launch_options(
            DesktopRepaintSignal::default(),
            DesktopLaunchOptions {
                auto_boot_rom_path: Some(PathBuf::from("missing_auto_boot_game.gba")),
                live_gba_session_machine_count: None,
            },
        );

        assert!(!desktop_app_state.has_active_gba_session());
        assert!(
            desktop_app_state
                .output_entries()
                .iter()
                .any(|entry| entry.message.contains("Auto-boot ROM path does not exist"))
        );

        desktop_app_state.output_entries.clear();
    }

    #[test]
    fn open_parent_game_library_folder_updates_settings_path() {
        let mut desktop_app_state = DesktopAppState::load();
        desktop_app_state.settings.game_library_path = "C:/roms/gba".to_string();

        desktop_app_state.open_parent_game_library_folder();

        assert_eq!(desktop_app_state.game_library_path(), "C:/roms");
    }

    #[test]
    fn activating_parent_navigation_entry_opens_the_parent_library_folder() {
        let test_directory = create_unique_test_directory();
        let nested_directory = test_directory.join("gba");
        fs::create_dir_all(&nested_directory).unwrap();

        let mut desktop_app_state = DesktopAppState::load();
        desktop_app_state.settings.game_library_path = nested_directory.display().to_string();
        desktop_app_state.refresh_game_library();
        let parent_entry_path = desktop_app_state
            .game_library_entries()
            .first()
            .filter(|entry| entry.is_parent_navigation)
            .map(|entry| entry.path.clone())
            .unwrap();

        desktop_app_state.activate_entry(parent_entry_path);

        assert_eq!(PathBuf::from(desktop_app_state.game_library_path()), test_directory);

        fs::remove_dir_all(test_directory).unwrap();
    }

    #[test]
    fn supported_game_library_file_accepts_gba_extension_case_insensitively() {
        assert!(is_supported_game_library_file(Path::new("test.gba")));
        assert!(is_supported_game_library_file(Path::new("TEST.GBA")));
    }

    #[test]
    fn supported_game_library_file_rejects_zip_and_extensionless_files() {
        assert!(!is_supported_game_library_file(Path::new("archive.zip")));
        assert!(!is_supported_game_library_file(Path::new("README")));
    }

    #[test]
    fn refresh_game_library_filters_out_non_game_files_but_keeps_directories() {
        let test_directory = create_unique_test_directory();
        let games_directory = test_directory.join("games");
        fs::create_dir_all(&games_directory).unwrap();
        fs::write(test_directory.join("Pokemon Emerald.gba"), b"test").unwrap();
        fs::write(test_directory.join("Pokemon Emerald.zip"), b"test").unwrap();
        fs::write(test_directory.join("notes.txt"), b"test").unwrap();

        let mut desktop_app_state = DesktopAppState::load();
        desktop_app_state.settings.game_library_path = test_directory.display().to_string();

        desktop_app_state.refresh_game_library();

        let entry_names = desktop_app_state
            .game_library_entries()
            .iter()
            .map(|entry| entry.name.as_str())
            .collect::<Vec<_>>();
        assert_eq!(entry_names, vec!["..", "games", "Pokemon Emerald.gba"]);
        assert!(
            desktop_app_state
                .game_library_entries()
                .first()
                .is_some_and(|entry| entry.is_parent_navigation)
        );

        fs::remove_dir_all(test_directory).unwrap();
    }

    fn create_unique_test_directory() -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let test_directory = std::env::temp_dir().join(format!("dolrus_game_library_filter_test_{unique_suffix}"));
        fs::create_dir_all(&test_directory).unwrap();
        test_directory
    }
}
