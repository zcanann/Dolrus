use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use common_errors::DolrusError;
use serde::{Deserialize, Serialize};

use crate::app_desktop_repository_root::{current_executable_directory, discover_repository_root};

const DEFAULT_DIAGNOSTICS_DIRECTORY_NAME: &str = "app-desktop-gc-wii-disc-diagnostics";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppDesktopGcWiiDiscDiagnosticsOptions {
    disc_file_path: PathBuf,
    game_library_gc_wii_disc_query: Option<String>,
    diagnostics_directory_path: Option<PathBuf>,
    gamecube_ipl_file_path: Option<PathBuf>,
    maximum_apploader_callback_instruction_count: u64,
    main_dol_instruction_count: u64,
    main_dol_trace_instruction_count: u64,
    main_dol_read_capture_limit: u64,
    main_dol_write_capture_limit: u64,
    main_dol_capture_address_range: Option<(u32, u32)>,
    wii_common_keys: Vec<(u8, [u8; 16])>,
}

impl AppDesktopGcWiiDiscDiagnosticsOptions {
    pub fn new(disc_file_path: PathBuf) -> Self {
        Self {
            disc_file_path,
            game_library_gc_wii_disc_query: None,
            diagnostics_directory_path: None,
            gamecube_ipl_file_path: None,
            maximum_apploader_callback_instruction_count: 0x100,
            main_dol_instruction_count: 1,
            main_dol_trace_instruction_count: 0,
            main_dol_read_capture_limit: 0,
            main_dol_write_capture_limit: 0,
            main_dol_capture_address_range: None,
            wii_common_keys: Vec::new(),
        }
    }

    pub fn with_game_library_gc_wii_disc_query<DiscQuery>(
        mut self,
        game_library_gc_wii_disc_query: DiscQuery,
    ) -> Self
    where
        DiscQuery: Into<String>,
    {
        self.game_library_gc_wii_disc_query = Some(game_library_gc_wii_disc_query.into());
        self
    }

    pub fn with_diagnostics_directory_path(
        mut self,
        diagnostics_directory_path: PathBuf,
    ) -> Self {
        self.diagnostics_directory_path = Some(diagnostics_directory_path);
        self
    }

    pub fn with_gamecube_ipl_file_path(
        mut self,
        gamecube_ipl_file_path: PathBuf,
    ) -> Self {
        self.gamecube_ipl_file_path = Some(gamecube_ipl_file_path);
        self
    }

    pub fn with_maximum_apploader_callback_instruction_count(
        mut self,
        maximum_apploader_callback_instruction_count: u64,
    ) -> Self {
        self.maximum_apploader_callback_instruction_count = maximum_apploader_callback_instruction_count;
        self
    }

    pub fn with_main_dol_instruction_count(
        mut self,
        main_dol_instruction_count: u64,
    ) -> Self {
        self.main_dol_instruction_count = main_dol_instruction_count;
        self
    }

    pub fn with_main_dol_trace_instruction_count(
        mut self,
        main_dol_trace_instruction_count: u64,
    ) -> Self {
        self.main_dol_trace_instruction_count = main_dol_trace_instruction_count;
        self
    }

    pub fn with_main_dol_read_capture_limit(
        mut self,
        main_dol_read_capture_limit: u64,
    ) -> Self {
        self.main_dol_read_capture_limit = main_dol_read_capture_limit;
        self
    }

    pub fn with_main_dol_write_capture_limit(
        mut self,
        main_dol_write_capture_limit: u64,
    ) -> Self {
        self.main_dol_write_capture_limit = main_dol_write_capture_limit;
        self
    }

    pub fn with_main_dol_capture_address_range(
        mut self,
        start_address: u32,
        end_address_exclusive: u32,
    ) -> Self {
        self.main_dol_capture_address_range = Some((start_address, end_address_exclusive));
        self
    }

    pub fn with_wii_common_key(
        mut self,
        common_key_index: u8,
        common_key_bytes: [u8; 16],
    ) -> Self {
        self.wii_common_keys.push((common_key_index, common_key_bytes));
        self
    }

    pub fn disc_file_path(&self) -> &Path {
        &self.disc_file_path
    }

    pub fn game_library_gc_wii_disc_query(&self) -> Option<&str> {
        self.game_library_gc_wii_disc_query.as_deref()
    }

    pub fn diagnostics_directory_path(&self) -> Option<&Path> {
        self.diagnostics_directory_path.as_deref()
    }

    pub fn gamecube_ipl_file_path(&self) -> Option<&Path> {
        self.gamecube_ipl_file_path.as_deref()
    }

    pub const fn maximum_apploader_callback_instruction_count(&self) -> u64 {
        self.maximum_apploader_callback_instruction_count
    }

    pub const fn main_dol_instruction_count(&self) -> u64 {
        self.main_dol_instruction_count
    }

    pub const fn main_dol_trace_instruction_count(&self) -> u64 {
        self.main_dol_trace_instruction_count
    }

    pub const fn main_dol_read_capture_limit(&self) -> u64 {
        self.main_dol_read_capture_limit
    }

    pub const fn main_dol_write_capture_limit(&self) -> u64 {
        self.main_dol_write_capture_limit
    }

    pub const fn main_dol_capture_address_range(&self) -> Option<(u32, u32)> {
        self.main_dol_capture_address_range
    }

    pub fn wii_common_keys(&self) -> &[(u8, [u8; 16])] {
        &self.wii_common_keys
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AppDesktopGcWiiDiscDiagnosticsPlan {
    disc_file_path: PathBuf,
    #[serde(default)]
    game_library_gc_wii_disc_query: Option<String>,
    diagnostics_directory_path: PathBuf,
    gamecube_ipl_file_path: Option<PathBuf>,
    maximum_apploader_callback_instruction_count: u64,
    main_dol_instruction_count: u64,
    main_dol_trace_instruction_count: u64,
    main_dol_read_capture_limit: u64,
    main_dol_write_capture_limit: u64,
    main_dol_capture_address_range: Option<(u32, u32)>,
    wii_common_keys: Vec<(u8, [u8; 16])>,
}

impl AppDesktopGcWiiDiscDiagnosticsPlan {
    pub fn disc_file_path(&self) -> &Path {
        &self.disc_file_path
    }

    pub fn game_library_gc_wii_disc_query(&self) -> Option<&str> {
        self.game_library_gc_wii_disc_query.as_deref()
    }

    pub fn diagnostics_directory_path(&self) -> &Path {
        &self.diagnostics_directory_path
    }

    pub fn gamecube_ipl_file_path(&self) -> Option<&Path> {
        self.gamecube_ipl_file_path.as_deref()
    }

    pub const fn maximum_apploader_callback_instruction_count(&self) -> u64 {
        self.maximum_apploader_callback_instruction_count
    }

    pub const fn main_dol_instruction_count(&self) -> u64 {
        self.main_dol_instruction_count
    }

    pub const fn main_dol_trace_instruction_count(&self) -> u64 {
        self.main_dol_trace_instruction_count
    }

    pub const fn main_dol_read_capture_limit(&self) -> u64 {
        self.main_dol_read_capture_limit
    }

    pub const fn main_dol_write_capture_limit(&self) -> u64 {
        self.main_dol_write_capture_limit
    }

    pub const fn main_dol_capture_address_range(&self) -> Option<(u32, u32)> {
        self.main_dol_capture_address_range
    }

    pub fn wii_common_keys(&self) -> &[(u8, [u8; 16])] {
        &self.wii_common_keys
    }

    pub fn to_headless_command_arguments(&self) -> Vec<String> {
        let mut command_arguments = vec!["gc-wii-disc-diagnostics".to_owned()];
        append_gc_wii_disc_source_command_arguments(&mut command_arguments, &self.disc_file_path, self.game_library_gc_wii_disc_query.as_deref());
        command_arguments.push("--diagnostics-directory".to_owned());
        command_arguments.push(self.diagnostics_directory_path.display().to_string());

        if let Some(gamecube_ipl_file_path) = &self.gamecube_ipl_file_path {
            command_arguments.push("--gamecube-ipl-file".to_owned());
            command_arguments.push(gamecube_ipl_file_path.display().to_string());
        }

        command_arguments.push("--max-apploader-callback-instructions".to_owned());
        command_arguments.push(self.maximum_apploader_callback_instruction_count.to_string());
        command_arguments.push("--main-dol-instructions".to_owned());
        command_arguments.push(self.main_dol_instruction_count.to_string());
        command_arguments.push("--main-dol-trace-instructions".to_owned());
        command_arguments.push(self.main_dol_trace_instruction_count.to_string());
        command_arguments.push("--main-dol-read-capture-limit".to_owned());
        command_arguments.push(self.main_dol_read_capture_limit.to_string());
        command_arguments.push("--main-dol-write-capture-limit".to_owned());
        command_arguments.push(self.main_dol_write_capture_limit.to_string());

        if let Some((start_address, end_address_exclusive)) = self.main_dol_capture_address_range {
            command_arguments.push("--main-dol-capture-address-start".to_owned());
            command_arguments.push(format!("{start_address:#010X}"));
            command_arguments.push("--main-dol-capture-address-end".to_owned());
            command_arguments.push(format!("{end_address_exclusive:#010X}"));
        }

        for (common_key_index, common_key_bytes) in &self.wii_common_keys {
            command_arguments.push("--wii-common-key".to_owned());
            command_arguments.push(format!("{common_key_index}={}", format_common_key_bytes(*common_key_bytes)));
        }

        command_arguments
    }

    pub fn to_headless_inspection_command_arguments(&self) -> Vec<String> {
        let mut command_arguments = vec!["gc-wii-disc-inspect".to_owned()];
        append_gc_wii_disc_source_command_arguments(&mut command_arguments, &self.disc_file_path, self.game_library_gc_wii_disc_query.as_deref());

        if let Some(gamecube_ipl_file_path) = &self.gamecube_ipl_file_path {
            command_arguments.push("--gamecube-ipl-file".to_owned());
            command_arguments.push(gamecube_ipl_file_path.display().to_string());
        }

        append_wii_common_key_command_arguments(&mut command_arguments, &self.wii_common_keys);
        command_arguments
    }

    pub fn to_headless_boot_state_command_arguments(&self) -> Vec<String> {
        let mut command_arguments = vec!["gc-wii-disc-boot-state".to_owned()];
        append_gc_wii_disc_source_command_arguments(&mut command_arguments, &self.disc_file_path, self.game_library_gc_wii_disc_query.as_deref());

        if let Some(gamecube_ipl_file_path) = &self.gamecube_ipl_file_path {
            command_arguments.push("--gamecube-ipl-file".to_owned());
            command_arguments.push(gamecube_ipl_file_path.display().to_string());
        }

        command_arguments.push("--max-apploader-callback-instructions".to_owned());
        command_arguments.push(self.maximum_apploader_callback_instruction_count.to_string());
        append_wii_common_key_command_arguments(&mut command_arguments, &self.wii_common_keys);
        command_arguments
    }

    pub fn to_headless_main_dol_step_command_arguments(&self) -> Vec<String> {
        let mut command_arguments = vec!["gc-wii-disc-main-dol-step".to_owned()];
        append_gc_wii_disc_source_command_arguments(&mut command_arguments, &self.disc_file_path, self.game_library_gc_wii_disc_query.as_deref());

        if let Some(gamecube_ipl_file_path) = &self.gamecube_ipl_file_path {
            command_arguments.push("--gamecube-ipl-file".to_owned());
            command_arguments.push(gamecube_ipl_file_path.display().to_string());
        }

        command_arguments.push("--max-apploader-callback-instructions".to_owned());
        command_arguments.push(self.maximum_apploader_callback_instruction_count.to_string());
        command_arguments.push("--main-dol-instructions".to_owned());
        command_arguments.push(self.main_dol_instruction_count.to_string());
        command_arguments.push("--main-dol-trace-instructions".to_owned());
        command_arguments.push(self.main_dol_trace_instruction_count.to_string());
        command_arguments.push("--main-dol-read-capture-limit".to_owned());
        command_arguments.push(self.main_dol_read_capture_limit.to_string());
        command_arguments.push("--main-dol-write-capture-limit".to_owned());
        command_arguments.push(self.main_dol_write_capture_limit.to_string());

        if let Some((start_address, end_address_exclusive)) = self.main_dol_capture_address_range {
            command_arguments.push("--main-dol-capture-address-start".to_owned());
            command_arguments.push(format!("{start_address:#010X}"));
            command_arguments.push("--main-dol-capture-address-end".to_owned());
            command_arguments.push(format!("{end_address_exclusive:#010X}"));
        }

        append_wii_common_key_command_arguments(&mut command_arguments, &self.wii_common_keys);
        command_arguments
    }

    pub(crate) fn with_restored_diagnostics_directory_path(
        mut self,
        diagnostics_directory_path: PathBuf,
    ) -> Self {
        self.diagnostics_directory_path = diagnostics_directory_path;
        self
    }

    pub(crate) fn with_restored_media_file_paths(
        mut self,
        disc_file_path: PathBuf,
        gamecube_ipl_file_path: Option<PathBuf>,
    ) -> Self {
        self.disc_file_path = disc_file_path;
        self.gamecube_ipl_file_path = gamecube_ipl_file_path;
        self
    }
}

pub fn build_gc_wii_disc_diagnostics_plan(
    working_directory: &Path,
    options: &AppDesktopGcWiiDiscDiagnosticsOptions,
) -> Result<AppDesktopGcWiiDiscDiagnosticsPlan, DolrusError> {
    build_gc_wii_disc_diagnostics_plan_with_search_root(working_directory, options, current_executable_directory().as_deref())
}

pub(crate) fn default_gc_wii_disc_diagnostics_directory_path(working_directory: &Path) -> PathBuf {
    default_diagnostics_directory_path_with_search_root(working_directory, current_executable_directory().as_deref())
}

fn build_gc_wii_disc_diagnostics_plan_with_search_root(
    working_directory: &Path,
    options: &AppDesktopGcWiiDiscDiagnosticsOptions,
    additional_search_root: Option<&Path>,
) -> Result<AppDesktopGcWiiDiscDiagnosticsPlan, DolrusError> {
    let diagnostics_directory_path = options
        .diagnostics_directory_path()
        .map(PathBuf::from)
        .unwrap_or_else(|| default_diagnostics_directory_path_with_search_root(working_directory, additional_search_root));

    Ok(AppDesktopGcWiiDiscDiagnosticsPlan {
        disc_file_path: options.disc_file_path().to_path_buf(),
        game_library_gc_wii_disc_query: options.game_library_gc_wii_disc_query().map(str::to_owned),
        diagnostics_directory_path,
        gamecube_ipl_file_path: options.gamecube_ipl_file_path().map(PathBuf::from),
        maximum_apploader_callback_instruction_count: options.maximum_apploader_callback_instruction_count(),
        main_dol_instruction_count: options.main_dol_instruction_count(),
        main_dol_trace_instruction_count: options.main_dol_trace_instruction_count(),
        main_dol_read_capture_limit: options.main_dol_read_capture_limit(),
        main_dol_write_capture_limit: options.main_dol_write_capture_limit(),
        main_dol_capture_address_range: options.main_dol_capture_address_range(),
        wii_common_keys: options.wii_common_keys().to_vec(),
    })
}

fn default_diagnostics_directory_path_with_search_root(
    working_directory: &Path,
    additional_search_root: Option<&Path>,
) -> PathBuf {
    if let Some(repository_root) = discover_repository_root(working_directory, additional_search_root) {
        return repository_root
            .join("captures")
            .join(DEFAULT_DIAGNOSTICS_DIRECTORY_NAME);
    }

    working_directory
        .join("captures")
        .join(DEFAULT_DIAGNOSTICS_DIRECTORY_NAME)
}

fn format_common_key_bytes(common_key_bytes: [u8; 16]) -> String {
    let mut formatted_common_key_bytes = String::with_capacity(common_key_bytes.len() * 2);
    for common_key_byte in common_key_bytes {
        let _ = write!(formatted_common_key_bytes, "{common_key_byte:02X}");
    }

    formatted_common_key_bytes
}

fn append_gc_wii_disc_source_command_arguments(
    command_arguments: &mut Vec<String>,
    disc_file_path: &Path,
    game_library_gc_wii_disc_query: Option<&str>,
) {
    if let Some(game_library_gc_wii_disc_query) = game_library_gc_wii_disc_query {
        command_arguments.push("--game-library-gc-wii-disc".to_owned());
        command_arguments.push(game_library_gc_wii_disc_query.to_owned());
    } else {
        command_arguments.push("--disc-file".to_owned());
        command_arguments.push(disc_file_path.display().to_string());
    }
}

fn append_wii_common_key_command_arguments(
    command_arguments: &mut Vec<String>,
    wii_common_keys: &[(u8, [u8; 16])],
) {
    for (common_key_index, common_key_bytes) in wii_common_keys {
        command_arguments.push("--wii-common-key".to_owned());
        command_arguments.push(format!("{common_key_index}={}", format_common_key_bytes(*common_key_bytes)));
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{
        AppDesktopGcWiiDiscDiagnosticsOptions, build_gc_wii_disc_diagnostics_plan, build_gc_wii_disc_diagnostics_plan_with_search_root,
        default_diagnostics_directory_path_with_search_root,
    };

    #[test]
    fn build_gc_wii_disc_diagnostics_plan_defaults_to_the_repo_capture_directory() {
        let temporary_repository_root = create_temporary_repository_layout("default-diagnostics-directory");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let plan = build_gc_wii_disc_diagnostics_plan(
            &nested_working_directory,
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Wind Waker.gcm")),
        )
        .unwrap();

        assert_eq!(
            plan.diagnostics_directory_path(),
            temporary_repository_root
                .join("captures")
                .join("app-desktop-gc-wii-disc-diagnostics")
                .as_path()
        );
        assert_eq!(
            plan.to_headless_command_arguments(),
            vec![
                "gc-wii-disc-diagnostics".to_owned(),
                "--disc-file".to_owned(),
                "C:/roms/Wind Waker.gcm".to_owned(),
                "--diagnostics-directory".to_owned(),
                temporary_repository_root
                    .join("captures")
                    .join("app-desktop-gc-wii-disc-diagnostics")
                    .display()
                    .to_string(),
                "--max-apploader-callback-instructions".to_owned(),
                "256".to_owned(),
                "--main-dol-instructions".to_owned(),
                "1".to_owned(),
                "--main-dol-trace-instructions".to_owned(),
                "0".to_owned(),
                "--main-dol-read-capture-limit".to_owned(),
                "0".to_owned(),
                "--main-dol-write-capture-limit".to_owned(),
                "0".to_owned(),
            ]
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn build_gc_wii_disc_diagnostics_plan_formats_common_keys_and_capture_ranges() {
        let plan = build_gc_wii_disc_diagnostics_plan_with_search_root(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Galaxy.iso"))
                .with_diagnostics_directory_path(PathBuf::from("C:/captures/gc-wii"))
                .with_gamecube_ipl_file_path(PathBuf::from("C:/roms/ipl.bin"))
                .with_maximum_apploader_callback_instruction_count(64)
                .with_main_dol_instruction_count(18)
                .with_main_dol_trace_instruction_count(4)
                .with_main_dol_read_capture_limit(3)
                .with_main_dol_write_capture_limit(2)
                .with_main_dol_capture_address_range(0x8000_3200, 0x8000_3210)
                .with_wii_common_key(1, [0x42; 16]),
            None,
        )
        .unwrap();

        assert_eq!(
            plan.to_headless_command_arguments(),
            vec![
                "gc-wii-disc-diagnostics".to_owned(),
                "--disc-file".to_owned(),
                "C:/roms/Galaxy.iso".to_owned(),
                "--diagnostics-directory".to_owned(),
                "C:/captures/gc-wii".to_owned(),
                "--gamecube-ipl-file".to_owned(),
                "C:/roms/ipl.bin".to_owned(),
                "--max-apploader-callback-instructions".to_owned(),
                "64".to_owned(),
                "--main-dol-instructions".to_owned(),
                "18".to_owned(),
                "--main-dol-trace-instructions".to_owned(),
                "4".to_owned(),
                "--main-dol-read-capture-limit".to_owned(),
                "3".to_owned(),
                "--main-dol-write-capture-limit".to_owned(),
                "2".to_owned(),
                "--main-dol-capture-address-start".to_owned(),
                "0x80003200".to_owned(),
                "--main-dol-capture-address-end".to_owned(),
                "0x80003210".to_owned(),
                "--wii-common-key".to_owned(),
                "1=42424242424242424242424242424242".to_owned(),
            ]
        );
    }

    #[test]
    fn build_gc_wii_disc_diagnostics_plan_prefers_repo_disc_queries_in_headless_arguments() {
        let plan = build_gc_wii_disc_diagnostics_plan_with_search_root(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Wind Waker.gcm"))
                .with_game_library_gc_wii_disc_query("Wind Waker.gcm")
                .with_diagnostics_directory_path(PathBuf::from("C:/captures/gc-wii")),
            None,
        )
        .unwrap();

        assert_eq!(plan.disc_file_path(), Path::new("C:/roms/Wind Waker.gcm"));
        assert_eq!(plan.game_library_gc_wii_disc_query(), Some("Wind Waker.gcm"));
        assert_eq!(
            plan.to_headless_command_arguments(),
            vec![
                "gc-wii-disc-diagnostics".to_owned(),
                "--game-library-gc-wii-disc".to_owned(),
                "Wind Waker.gcm".to_owned(),
                "--diagnostics-directory".to_owned(),
                "C:/captures/gc-wii".to_owned(),
                "--max-apploader-callback-instructions".to_owned(),
                "256".to_owned(),
                "--main-dol-instructions".to_owned(),
                "1".to_owned(),
                "--main-dol-trace-instructions".to_owned(),
                "0".to_owned(),
                "--main-dol-read-capture-limit".to_owned(),
                "0".to_owned(),
                "--main-dol-write-capture-limit".to_owned(),
                "0".to_owned(),
            ]
        );
    }

    #[test]
    fn build_gc_wii_disc_diagnostics_plan_formats_headless_inspection_boot_state_and_main_dol_step_arguments() {
        let plan = build_gc_wii_disc_diagnostics_plan_with_search_root(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Galaxy.iso"))
                .with_game_library_gc_wii_disc_query("Galaxy.iso")
                .with_diagnostics_directory_path(PathBuf::from("C:/captures/gc-wii"))
                .with_gamecube_ipl_file_path(PathBuf::from("C:/roms/ipl.bin"))
                .with_maximum_apploader_callback_instruction_count(64)
                .with_main_dol_instruction_count(18)
                .with_wii_common_key(1, [0x42; 16]),
            None,
        )
        .unwrap();

        assert_eq!(
            plan.to_headless_inspection_command_arguments(),
            vec![
                "gc-wii-disc-inspect".to_owned(),
                "--game-library-gc-wii-disc".to_owned(),
                "Galaxy.iso".to_owned(),
                "--gamecube-ipl-file".to_owned(),
                "C:/roms/ipl.bin".to_owned(),
                "--wii-common-key".to_owned(),
                "1=42424242424242424242424242424242".to_owned(),
            ]
        );
        assert_eq!(
            plan.to_headless_boot_state_command_arguments(),
            vec![
                "gc-wii-disc-boot-state".to_owned(),
                "--game-library-gc-wii-disc".to_owned(),
                "Galaxy.iso".to_owned(),
                "--gamecube-ipl-file".to_owned(),
                "C:/roms/ipl.bin".to_owned(),
                "--max-apploader-callback-instructions".to_owned(),
                "64".to_owned(),
                "--wii-common-key".to_owned(),
                "1=42424242424242424242424242424242".to_owned(),
            ]
        );
        assert_eq!(
            plan.to_headless_main_dol_step_command_arguments(),
            vec![
                "gc-wii-disc-main-dol-step".to_owned(),
                "--game-library-gc-wii-disc".to_owned(),
                "Galaxy.iso".to_owned(),
                "--gamecube-ipl-file".to_owned(),
                "C:/roms/ipl.bin".to_owned(),
                "--max-apploader-callback-instructions".to_owned(),
                "64".to_owned(),
                "--main-dol-instructions".to_owned(),
                "18".to_owned(),
                "--main-dol-trace-instructions".to_owned(),
                "0".to_owned(),
                "--main-dol-read-capture-limit".to_owned(),
                "0".to_owned(),
                "--main-dol-write-capture-limit".to_owned(),
                "0".to_owned(),
                "--wii-common-key".to_owned(),
                "1=42424242424242424242424242424242".to_owned(),
            ]
        );
    }

    #[test]
    fn default_diagnostics_directory_path_falls_back_to_the_executable_repo_root() {
        let temporary_repository_root = create_temporary_repository_layout("default-diagnostics-directory-fallback");
        let isolated_working_directory = temporary_repository_root
            .parent()
            .unwrap()
            .join("dolrus-app-desktop-outside-repo");
        fs::create_dir_all(&isolated_working_directory).unwrap();

        let diagnostics_directory_path = default_diagnostics_directory_path_with_search_root(
            &isolated_working_directory,
            Some(
                temporary_repository_root
                    .join("dolrus")
                    .join("target")
                    .join("debug")
                    .as_path(),
            ),
        );

        assert_eq!(
            diagnostics_directory_path,
            temporary_repository_root
                .join("captures")
                .join("app-desktop-gc-wii-disc-diagnostics")
        );

        if isolated_working_directory.exists() {
            fs::remove_dir_all(&isolated_working_directory).unwrap();
        }
        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root = std::env::temp_dir().join(format!("dolrus-app-desktop-gc-wii-plan-{test_name}-{}-{unique_suffix}", std::process::id()));

        if temporary_repository_root.exists() {
            fs::remove_dir_all(&temporary_repository_root).unwrap();
        }

        fs::create_dir_all(temporary_repository_root.join("game_library").join("gba")).unwrap();
        fs::create_dir_all(temporary_repository_root.join("dolrus").join("source")).unwrap();
        fs::create_dir_all(
            temporary_repository_root
                .join("dolrus")
                .join("target")
                .join("debug"),
        )
        .unwrap();
        fs::create_dir_all(temporary_repository_root.join("captures")).unwrap();
        fs::write(temporary_repository_root.join("AGENTS.md"), "# test").unwrap();

        temporary_repository_root
    }
}
