use std::path::Path;
use std::process::Command;

use common_errors::DolrusError;

use crate::AppDesktopGcWiiDiscDiagnosticsPlan;
use crate::app_desktop_command_line::build_command_line;

const DESKTOP_RETRY_PROGRAM: &str = "cargo";
const HEADLESS_BRIDGE_PROGRAM: &str = "cargo";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum AppDesktopGcWiiHeadlessBridgeCommandKind<'path> {
    Diagnostics,
    Inspection,
    BootState { launch_capture_json_file_path: &'path Path },
    MainDolStep { launch_capture_json_file_path: &'path Path },
}

fn build_gc_wii_headless_bridge_command_arguments(diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan) -> Vec<String> {
    build_gc_wii_headless_bridge_command_arguments_for_kind(diagnostics_plan, AppDesktopGcWiiHeadlessBridgeCommandKind::Diagnostics)
}

fn build_gc_wii_desktop_retry_command_arguments(diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan) -> Vec<String> {
    let mut command_arguments = vec![
        "run".to_owned(),
        "-q".to_owned(),
        "-p".to_owned(),
        "app-desktop".to_owned(),
        "--".to_owned(),
    ];
    command_arguments.extend(diagnostics_plan.to_headless_command_arguments());
    command_arguments
}

fn build_gc_wii_inspection_headless_bridge_command_arguments(diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan) -> Vec<String> {
    build_gc_wii_headless_bridge_command_arguments_for_kind(diagnostics_plan, AppDesktopGcWiiHeadlessBridgeCommandKind::Inspection)
}

fn build_gc_wii_boot_state_headless_bridge_command_arguments(
    diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
    launch_capture_json_file_path: &Path,
) -> Vec<String> {
    build_gc_wii_headless_bridge_command_arguments_for_kind(
        diagnostics_plan,
        AppDesktopGcWiiHeadlessBridgeCommandKind::BootState { launch_capture_json_file_path },
    )
}

fn build_gc_wii_main_dol_step_headless_bridge_command_arguments(
    diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
    launch_capture_json_file_path: &Path,
) -> Vec<String> {
    build_gc_wii_headless_bridge_command_arguments_for_kind(
        diagnostics_plan,
        AppDesktopGcWiiHeadlessBridgeCommandKind::MainDolStep { launch_capture_json_file_path },
    )
}

fn build_gc_wii_headless_bridge_command_arguments_for_kind(
    diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
    command_kind: AppDesktopGcWiiHeadlessBridgeCommandKind<'_>,
) -> Vec<String> {
    let mut command_arguments = vec![
        "run".to_owned(),
        "-q".to_owned(),
        "-p".to_owned(),
        "app-headless".to_owned(),
        "--".to_owned(),
    ];

    match command_kind {
        AppDesktopGcWiiHeadlessBridgeCommandKind::Diagnostics => {
            command_arguments.extend(diagnostics_plan.to_headless_command_arguments());
        }
        AppDesktopGcWiiHeadlessBridgeCommandKind::Inspection => {
            command_arguments.extend(diagnostics_plan.to_headless_inspection_command_arguments());
        }
        AppDesktopGcWiiHeadlessBridgeCommandKind::BootState { launch_capture_json_file_path } => {
            command_arguments.extend(diagnostics_plan.to_headless_boot_state_command_arguments());
            command_arguments.push("--launch-capture-json-file".to_owned());
            command_arguments.push(launch_capture_json_file_path.display().to_string());
        }
        AppDesktopGcWiiHeadlessBridgeCommandKind::MainDolStep { launch_capture_json_file_path } => {
            command_arguments.extend(diagnostics_plan.to_headless_main_dol_step_command_arguments());
            command_arguments.push("--launch-capture-json-file".to_owned());
            command_arguments.push(launch_capture_json_file_path.display().to_string());
        }
    }

    command_arguments
}

pub(crate) fn build_gc_wii_headless_bridge_command_line(diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan) -> String {
    let command_arguments = build_gc_wii_headless_bridge_command_arguments(diagnostics_plan);
    build_command_line(HEADLESS_BRIDGE_PROGRAM, &command_arguments)
}

pub(crate) fn build_gc_wii_desktop_retry_command_line(diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan) -> String {
    let command_arguments = build_gc_wii_desktop_retry_command_arguments(diagnostics_plan);
    build_command_line(DESKTOP_RETRY_PROGRAM, &command_arguments)
}

pub(crate) fn build_gc_wii_inspection_headless_bridge_command_line(diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan) -> String {
    let command_arguments = build_gc_wii_inspection_headless_bridge_command_arguments(diagnostics_plan);
    build_command_line(HEADLESS_BRIDGE_PROGRAM, &command_arguments)
}

pub(crate) fn build_gc_wii_boot_state_headless_bridge_command_line(
    diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
    launch_capture_json_file_path: &Path,
) -> String {
    let command_arguments = build_gc_wii_boot_state_headless_bridge_command_arguments(diagnostics_plan, launch_capture_json_file_path);
    build_command_line(HEADLESS_BRIDGE_PROGRAM, &command_arguments)
}

pub(crate) fn build_gc_wii_main_dol_step_headless_bridge_command_line(
    diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
    launch_capture_json_file_path: &Path,
) -> String {
    let command_arguments = build_gc_wii_main_dol_step_headless_bridge_command_arguments(diagnostics_plan, launch_capture_json_file_path);
    build_command_line(HEADLESS_BRIDGE_PROGRAM, &command_arguments)
}

pub fn execute_gc_wii_disc_diagnostics_through_headless_bridge(
    working_directory: &Path,
    diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
) -> Result<String, DolrusError> {
    execute_gc_wii_disc_diagnostics_through_headless_bridge_with_executor(working_directory, diagnostics_plan, run_command_for_gc_wii_headless_bridge)
}

pub(crate) fn execute_gc_wii_disc_inspection_through_headless_bridge(
    working_directory: &Path,
    diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
) -> Result<String, DolrusError> {
    execute_gc_wii_disc_inspection_through_headless_bridge_with_executor(working_directory, diagnostics_plan, run_command_for_gc_wii_headless_bridge)
}

pub(crate) fn execute_gc_wii_disc_boot_state_through_headless_bridge(
    working_directory: &Path,
    diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
    launch_capture_json_file_path: &Path,
) -> Result<String, DolrusError> {
    execute_gc_wii_disc_boot_state_through_headless_bridge_with_executor(
        working_directory,
        diagnostics_plan,
        launch_capture_json_file_path,
        run_command_for_gc_wii_headless_bridge,
    )
}

pub(crate) fn execute_gc_wii_disc_main_dol_step_through_headless_bridge(
    working_directory: &Path,
    diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
    launch_capture_json_file_path: &Path,
) -> Result<String, DolrusError> {
    execute_gc_wii_disc_main_dol_step_through_headless_bridge_with_executor(
        working_directory,
        diagnostics_plan,
        launch_capture_json_file_path,
        run_command_for_gc_wii_headless_bridge,
    )
}

fn execute_gc_wii_disc_diagnostics_through_headless_bridge_with_executor<CommandExecutor>(
    working_directory: &Path,
    diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
    command_executor: CommandExecutor,
) -> Result<String, DolrusError>
where
    CommandExecutor: FnOnce(&Path, &str, &[String]) -> Result<String, DolrusError>,
{
    let command_arguments = build_gc_wii_headless_bridge_command_arguments(diagnostics_plan);
    command_executor(working_directory, HEADLESS_BRIDGE_PROGRAM, &command_arguments)
}

fn execute_gc_wii_disc_inspection_through_headless_bridge_with_executor<CommandExecutor>(
    working_directory: &Path,
    diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
    command_executor: CommandExecutor,
) -> Result<String, DolrusError>
where
    CommandExecutor: FnOnce(&Path, &str, &[String]) -> Result<String, DolrusError>,
{
    let command_arguments = build_gc_wii_inspection_headless_bridge_command_arguments(diagnostics_plan);
    command_executor(working_directory, HEADLESS_BRIDGE_PROGRAM, &command_arguments)
}

fn execute_gc_wii_disc_boot_state_through_headless_bridge_with_executor<CommandExecutor>(
    working_directory: &Path,
    diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
    launch_capture_json_file_path: &Path,
    command_executor: CommandExecutor,
) -> Result<String, DolrusError>
where
    CommandExecutor: FnOnce(&Path, &str, &[String]) -> Result<String, DolrusError>,
{
    let command_arguments = build_gc_wii_boot_state_headless_bridge_command_arguments(diagnostics_plan, launch_capture_json_file_path);
    command_executor(working_directory, HEADLESS_BRIDGE_PROGRAM, &command_arguments)
}

fn execute_gc_wii_disc_main_dol_step_through_headless_bridge_with_executor<CommandExecutor>(
    working_directory: &Path,
    diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
    launch_capture_json_file_path: &Path,
    command_executor: CommandExecutor,
) -> Result<String, DolrusError>
where
    CommandExecutor: FnOnce(&Path, &str, &[String]) -> Result<String, DolrusError>,
{
    let command_arguments = build_gc_wii_main_dol_step_headless_bridge_command_arguments(diagnostics_plan, launch_capture_json_file_path);
    command_executor(working_directory, HEADLESS_BRIDGE_PROGRAM, &command_arguments)
}

fn run_command_for_gc_wii_headless_bridge(
    working_directory: &Path,
    command_program: &str,
    command_arguments: &[String],
) -> Result<String, DolrusError> {
    let command_line = build_command_line(command_program, command_arguments);
    let command_output = Command::new(command_program)
        .args(command_arguments)
        .current_dir(working_directory)
        .output()
        .map_err(|error| {
            DolrusError::new(format!(
                "app-desktop could not execute the current GC/Wii headless bridge command '{command_line}' from '{}': {error}",
                working_directory.display(),
            ))
        })?;
    let standard_output = String::from_utf8_lossy(&command_output.stdout)
        .trim()
        .to_owned();
    let standard_error = String::from_utf8_lossy(&command_output.stderr)
        .trim()
        .to_owned();

    if !command_output.status.success() {
        let exit_status = command_output
            .status
            .code()
            .map_or_else(|| "terminated by signal".to_owned(), |status_code| format!("exit code {status_code}"));
        let failure_details = if standard_error.is_empty() {
            if standard_output.is_empty() {
                "no output was captured".to_owned()
            } else {
                format!("stdout: {standard_output}")
            }
        } else if standard_output.is_empty() {
            format!("stderr: {standard_error}")
        } else {
            format!("stderr: {standard_error}; stdout: {standard_output}")
        };

        return Err(DolrusError::new(format!(
            "app-desktop GC/Wii headless bridge command '{command_line}' failed with {exit_status}: {failure_details}",
        )));
    }

    Ok(standard_output)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{
        build_gc_wii_boot_state_headless_bridge_command_arguments, build_gc_wii_boot_state_headless_bridge_command_line,
        build_gc_wii_desktop_retry_command_arguments, build_gc_wii_desktop_retry_command_line, build_gc_wii_headless_bridge_command_arguments,
        build_gc_wii_headless_bridge_command_line, build_gc_wii_inspection_headless_bridge_command_arguments,
        build_gc_wii_inspection_headless_bridge_command_line, build_gc_wii_main_dol_step_headless_bridge_command_arguments,
        build_gc_wii_main_dol_step_headless_bridge_command_line, execute_gc_wii_disc_boot_state_through_headless_bridge_with_executor,
        execute_gc_wii_disc_diagnostics_through_headless_bridge_with_executor, execute_gc_wii_disc_inspection_through_headless_bridge_with_executor,
        execute_gc_wii_disc_main_dol_step_through_headless_bridge_with_executor,
    };
    use crate::{AppDesktopGcWiiDiscDiagnosticsOptions, build_gc_wii_disc_diagnostics_plan};

    #[test]
    fn build_gc_wii_desktop_retry_command_arguments_prefixes_the_current_desktop_retry_invocation() {
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Wind Waker.gcm"))
                .with_diagnostics_directory_path(PathBuf::from("C:/captures/gc-wii")),
        )
        .unwrap();

        assert_eq!(
            build_gc_wii_desktop_retry_command_arguments(&diagnostics_plan),
            vec![
                "run".to_owned(),
                "-q".to_owned(),
                "-p".to_owned(),
                "app-desktop".to_owned(),
                "--".to_owned(),
                "gc-wii-disc-diagnostics".to_owned(),
                "--disc-file".to_owned(),
                "C:/roms/Wind Waker.gcm".to_owned(),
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
    fn build_gc_wii_desktop_retry_command_line_quotes_shell_sensitive_paths() {
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Mario & Luigi.gcm"))
                .with_diagnostics_directory_path(PathBuf::from("C:/captures/gc wii")),
        )
        .unwrap();

        assert_eq!(
            build_gc_wii_desktop_retry_command_line(&diagnostics_plan),
            "cargo run -q -p app-desktop -- gc-wii-disc-diagnostics --disc-file \"C:/roms/Mario & Luigi.gcm\" --diagnostics-directory \"C:/captures/gc wii\" --max-apploader-callback-instructions 256 --main-dol-instructions 1 --main-dol-trace-instructions 0 --main-dol-read-capture-limit 0 --main-dol-write-capture-limit 0"
        );
    }

    #[test]
    fn build_gc_wii_headless_bridge_command_arguments_prefixes_the_current_headless_bridge_invocation() {
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Wind Waker.gcm"))
                .with_diagnostics_directory_path(PathBuf::from("C:/captures/gc-wii")),
        )
        .unwrap();

        assert_eq!(
            build_gc_wii_headless_bridge_command_arguments(&diagnostics_plan),
            vec![
                "run".to_owned(),
                "-q".to_owned(),
                "-p".to_owned(),
                "app-headless".to_owned(),
                "--".to_owned(),
                "gc-wii-disc-diagnostics".to_owned(),
                "--disc-file".to_owned(),
                "C:/roms/Wind Waker.gcm".to_owned(),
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
    fn build_gc_wii_headless_bridge_command_line_quotes_shell_sensitive_paths() {
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Mario & Luigi.gcm"))
                .with_diagnostics_directory_path(PathBuf::from("C:/captures/gc wii")),
        )
        .unwrap();

        assert_eq!(
            build_gc_wii_headless_bridge_command_line(&diagnostics_plan),
            "cargo run -q -p app-headless -- gc-wii-disc-diagnostics --disc-file \"C:/roms/Mario & Luigi.gcm\" --diagnostics-directory \"C:/captures/gc wii\" --max-apploader-callback-instructions 256 --main-dol-instructions 1 --main-dol-trace-instructions 0 --main-dol-read-capture-limit 0 --main-dol-write-capture-limit 0"
        );
    }

    #[test]
    fn build_gc_wii_inspection_headless_bridge_command_arguments_prefixes_the_current_headless_inspection_invocation() {
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Mario Galaxy.iso"))
                .with_game_library_gc_wii_disc_query("Mario Galaxy.iso")
                .with_gamecube_ipl_file_path(PathBuf::from("C:/roms/gc-ipl.bin"))
                .with_wii_common_key(1, [0x42; 16]),
        )
        .unwrap();

        assert_eq!(
            build_gc_wii_inspection_headless_bridge_command_arguments(&diagnostics_plan),
            vec![
                "run".to_owned(),
                "-q".to_owned(),
                "-p".to_owned(),
                "app-headless".to_owned(),
                "--".to_owned(),
                "gc-wii-disc-inspect".to_owned(),
                "--game-library-gc-wii-disc".to_owned(),
                "Mario Galaxy.iso".to_owned(),
                "--gamecube-ipl-file".to_owned(),
                "C:/roms/gc-ipl.bin".to_owned(),
                "--wii-common-key".to_owned(),
                "1=42424242424242424242424242424242".to_owned(),
            ]
        );
    }

    #[test]
    fn build_gc_wii_inspection_headless_bridge_command_line_quotes_shell_sensitive_paths() {
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Mario & Luigi.iso"))
                .with_gamecube_ipl_file_path(PathBuf::from("C:/roms/gc ipl.bin")),
        )
        .unwrap();

        assert_eq!(
            build_gc_wii_inspection_headless_bridge_command_line(&diagnostics_plan),
            "cargo run -q -p app-headless -- gc-wii-disc-inspect --disc-file \"C:/roms/Mario & Luigi.iso\" --gamecube-ipl-file \"C:/roms/gc ipl.bin\""
        );
    }

    #[test]
    fn build_gc_wii_boot_state_headless_bridge_command_arguments_prefixes_the_current_headless_boot_state_invocation() {
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Mario Galaxy.iso"))
                .with_game_library_gc_wii_disc_query("Mario Galaxy.iso")
                .with_gamecube_ipl_file_path(PathBuf::from("C:/roms/gc-ipl.bin"))
                .with_wii_common_key(1, [0x42; 16]),
        )
        .unwrap();
        let launch_capture_json_file_path = Path::new("C:/captures/direct-boot-state.json");

        assert_eq!(
            build_gc_wii_boot_state_headless_bridge_command_arguments(&diagnostics_plan, launch_capture_json_file_path),
            vec![
                "run".to_owned(),
                "-q".to_owned(),
                "-p".to_owned(),
                "app-headless".to_owned(),
                "--".to_owned(),
                "gc-wii-disc-boot-state".to_owned(),
                "--game-library-gc-wii-disc".to_owned(),
                "Mario Galaxy.iso".to_owned(),
                "--gamecube-ipl-file".to_owned(),
                "C:/roms/gc-ipl.bin".to_owned(),
                "--max-apploader-callback-instructions".to_owned(),
                "256".to_owned(),
                "--wii-common-key".to_owned(),
                "1=42424242424242424242424242424242".to_owned(),
                "--launch-capture-json-file".to_owned(),
                "C:/captures/direct-boot-state.json".to_owned(),
            ]
        );
    }

    #[test]
    fn build_gc_wii_boot_state_headless_bridge_command_line_quotes_shell_sensitive_paths() {
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Mario & Luigi.iso"))
                .with_gamecube_ipl_file_path(PathBuf::from("C:/roms/gc ipl.bin")),
        )
        .unwrap();
        let launch_capture_json_file_path = Path::new("C:/captures/gc wii/direct boot state.json");

        assert_eq!(
            build_gc_wii_boot_state_headless_bridge_command_line(&diagnostics_plan, launch_capture_json_file_path),
            "cargo run -q -p app-headless -- gc-wii-disc-boot-state --disc-file \"C:/roms/Mario & Luigi.iso\" --gamecube-ipl-file \"C:/roms/gc ipl.bin\" --max-apploader-callback-instructions 256 --launch-capture-json-file \"C:/captures/gc wii/direct boot state.json\""
        );
    }

    #[test]
    fn build_gc_wii_main_dol_step_headless_bridge_command_arguments_prefixes_the_current_headless_main_dol_step_invocation() {
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Mario Galaxy.iso"))
                .with_game_library_gc_wii_disc_query("Mario Galaxy.iso")
                .with_gamecube_ipl_file_path(PathBuf::from("C:/roms/gc-ipl.bin"))
                .with_maximum_apploader_callback_instruction_count(96)
                .with_main_dol_instruction_count(18)
                .with_main_dol_trace_instruction_count(4)
                .with_main_dol_read_capture_limit(3)
                .with_main_dol_write_capture_limit(2)
                .with_main_dol_capture_address_range(0x8000_3200, 0x8000_3210)
                .with_wii_common_key(1, [0x42; 16]),
        )
        .unwrap();
        let launch_capture_json_file_path = Path::new("C:/captures/direct-main-dol-step.json");

        assert_eq!(
            build_gc_wii_main_dol_step_headless_bridge_command_arguments(&diagnostics_plan, launch_capture_json_file_path),
            vec![
                "run".to_owned(),
                "-q".to_owned(),
                "-p".to_owned(),
                "app-headless".to_owned(),
                "--".to_owned(),
                "gc-wii-disc-main-dol-step".to_owned(),
                "--game-library-gc-wii-disc".to_owned(),
                "Mario Galaxy.iso".to_owned(),
                "--gamecube-ipl-file".to_owned(),
                "C:/roms/gc-ipl.bin".to_owned(),
                "--max-apploader-callback-instructions".to_owned(),
                "96".to_owned(),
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
                "--launch-capture-json-file".to_owned(),
                "C:/captures/direct-main-dol-step.json".to_owned(),
            ]
        );
    }

    #[test]
    fn build_gc_wii_main_dol_step_headless_bridge_command_line_quotes_shell_sensitive_paths() {
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Mario & Luigi.iso"))
                .with_gamecube_ipl_file_path(PathBuf::from("C:/roms/gc ipl.bin"))
                .with_main_dol_instruction_count(2),
        )
        .unwrap();
        let launch_capture_json_file_path = Path::new("C:/captures/gc wii/direct main dol.json");

        assert_eq!(
            build_gc_wii_main_dol_step_headless_bridge_command_line(&diagnostics_plan, launch_capture_json_file_path),
            "cargo run -q -p app-headless -- gc-wii-disc-main-dol-step --disc-file \"C:/roms/Mario & Luigi.iso\" --gamecube-ipl-file \"C:/roms/gc ipl.bin\" --max-apploader-callback-instructions 256 --main-dol-instructions 2 --main-dol-trace-instructions 0 --main-dol-read-capture-limit 0 --main-dol-write-capture-limit 0 --launch-capture-json-file \"C:/captures/gc wii/direct main dol.json\""
        );
    }

    #[test]
    fn execute_gc_wii_disc_diagnostics_through_headless_bridge_passes_the_expected_command_to_the_executor() {
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Galaxy.iso"))
                .with_diagnostics_directory_path(PathBuf::from("C:/captures/gc-wii")),
        )
        .unwrap();

        let headless_output = execute_gc_wii_disc_diagnostics_through_headless_bridge_with_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &diagnostics_plan,
            |working_directory, command_program, command_arguments| {
                assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
                assert_eq!(command_program, "cargo");
                assert_eq!(command_arguments[0], "run");
                assert_eq!(command_arguments[3], "app-headless");
                assert_eq!(command_arguments[5], "gc-wii-disc-diagnostics");
                Ok("Dolrus headless GC/Wii disc diagnostics bundle completed.".to_owned())
            },
        )
        .unwrap();

        assert_eq!(headless_output, "Dolrus headless GC/Wii disc diagnostics bundle completed.");
    }

    #[test]
    fn execute_gc_wii_disc_inspection_through_headless_bridge_passes_the_expected_command_to_the_executor() {
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Galaxy.iso")).with_game_library_gc_wii_disc_query("Galaxy.iso"),
        )
        .unwrap();

        let headless_output = execute_gc_wii_disc_inspection_through_headless_bridge_with_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &diagnostics_plan,
            |working_directory, command_program, command_arguments| {
                assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
                assert_eq!(command_program, "cargo");
                assert_eq!(command_arguments[0], "run");
                assert_eq!(command_arguments[3], "app-headless");
                assert_eq!(command_arguments[5], "gc-wii-disc-inspect");
                Ok("Dolrus headless GC/Wii disc inspection completed.".to_owned())
            },
        )
        .unwrap();

        assert_eq!(headless_output, "Dolrus headless GC/Wii disc inspection completed.");
    }

    #[test]
    fn execute_gc_wii_disc_boot_state_through_headless_bridge_passes_the_expected_command_to_the_executor() {
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Galaxy.iso")).with_game_library_gc_wii_disc_query("Galaxy.iso"),
        )
        .unwrap();
        let launch_capture_json_file_path = Path::new("C:/captures/direct-boot-state.json");

        let headless_output = execute_gc_wii_disc_boot_state_through_headless_bridge_with_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &diagnostics_plan,
            launch_capture_json_file_path,
            |working_directory, command_program, command_arguments| {
                assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
                assert_eq!(command_program, "cargo");
                assert_eq!(command_arguments[0], "run");
                assert_eq!(command_arguments[3], "app-headless");
                assert_eq!(command_arguments[5], "gc-wii-disc-boot-state");
                assert_eq!(command_arguments[10], "--launch-capture-json-file");
                assert_eq!(command_arguments[11], "C:/captures/direct-boot-state.json");
                Ok("Dolrus headless GC/Wii disc boot-state capture completed.".to_owned())
            },
        )
        .unwrap();

        assert_eq!(headless_output, "Dolrus headless GC/Wii disc boot-state capture completed.");
    }

    #[test]
    fn execute_gc_wii_disc_main_dol_step_through_headless_bridge_passes_the_expected_command_to_the_executor() {
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Galaxy.iso")).with_game_library_gc_wii_disc_query("Galaxy.iso"),
        )
        .unwrap();
        let launch_capture_json_file_path = Path::new("C:/captures/direct-main-dol-step.json");

        let headless_output = execute_gc_wii_disc_main_dol_step_through_headless_bridge_with_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &diagnostics_plan,
            launch_capture_json_file_path,
            |working_directory, command_program, command_arguments| {
                assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
                assert_eq!(command_program, "cargo");
                assert_eq!(command_arguments[0], "run");
                assert_eq!(command_arguments[3], "app-headless");
                assert_eq!(command_arguments[5], "gc-wii-disc-main-dol-step");
                assert_eq!(command_arguments[18], "--launch-capture-json-file");
                assert_eq!(command_arguments[19], "C:/captures/direct-main-dol-step.json");
                Ok("Dolrus headless GC/Wii disc main-DOL step completed.".to_owned())
            },
        )
        .unwrap();

        assert_eq!(headless_output, "Dolrus headless GC/Wii disc main-DOL step completed.");
    }
}
