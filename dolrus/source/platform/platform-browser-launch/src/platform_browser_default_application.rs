use std::path::{Path, PathBuf};
use std::process::Command;

use common_errors::DolrusError;

const CALLER_LABEL_PLATFORM_BROWSER_LAUNCH: &str = "platform-browser-launch";

pub fn open_file_path_in_default_application(
    working_directory: &Path,
    file_path: &Path,
) -> Result<PathBuf, DolrusError> {
    open_file_path_in_default_application_with_launcher(working_directory, file_path, launch_file_path_in_default_application)
}

fn open_file_path_in_default_application_with_launcher<ApplicationLauncher>(
    working_directory: &Path,
    file_path: &Path,
    application_launcher: ApplicationLauncher,
) -> Result<PathBuf, DolrusError>
where
    ApplicationLauncher: FnOnce(&Path) -> Result<(), DolrusError>,
{
    let resolved_file_path = resolve_file_path(working_directory, file_path)?;
    application_launcher(&resolved_file_path)?;
    Ok(resolved_file_path)
}

fn resolve_file_path(
    working_directory: &Path,
    file_path: &Path,
) -> Result<PathBuf, DolrusError> {
    let resolved_file_path = if file_path.is_absolute() {
        file_path.to_path_buf()
    } else {
        working_directory.join(file_path)
    };

    if !resolved_file_path.is_file() {
        return Err(DolrusError::new(format!(
            "{CALLER_LABEL_PLATFORM_BROWSER_LAUNCH} could not open the file '{}' because it does not exist",
            resolved_file_path.display(),
        )));
    }

    Ok(resolved_file_path)
}

#[cfg(target_os = "windows")]
fn launch_file_path_in_default_application(file_path: &Path) -> Result<(), DolrusError> {
    run_default_application_launch_command("cmd", &["/C", "start", ""], file_path)
}

#[cfg(target_os = "macos")]
fn launch_file_path_in_default_application(file_path: &Path) -> Result<(), DolrusError> {
    run_default_application_launch_command("open", &[], file_path)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn launch_file_path_in_default_application(file_path: &Path) -> Result<(), DolrusError> {
    run_default_application_launch_command("xdg-open", &[], file_path)
}

fn run_default_application_launch_command(
    command_program: &str,
    command_arguments: &[&str],
    file_path: &Path,
) -> Result<(), DolrusError> {
    let command_output = Command::new(command_program)
        .args(command_arguments)
        .arg(file_path)
        .output()
        .map_err(|error| {
            DolrusError::new(format!(
                "{CALLER_LABEL_PLATFORM_BROWSER_LAUNCH} could not launch the file '{}' through '{command_program}': {error}",
                file_path.display(),
            ))
        })?;

    if !command_output.status.success() {
        let standard_output = String::from_utf8_lossy(&command_output.stdout)
            .trim()
            .to_owned();
        let standard_error = String::from_utf8_lossy(&command_output.stderr)
            .trim()
            .to_owned();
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
            "{CALLER_LABEL_PLATFORM_BROWSER_LAUNCH} could not open the file '{}' through '{command_program}' because the command failed with {exit_status}: {failure_details}",
            file_path.display(),
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    use common_errors::DolrusError;

    use super::open_file_path_in_default_application_with_launcher;

    #[test]
    fn open_file_path_in_default_application_resolves_relative_paths_from_the_working_directory() {
        let temporary_working_directory = create_temporary_working_directory("open-relative-file");
        let file_path = temporary_working_directory
            .join("captures")
            .join("manifest.json");
        fs::create_dir_all(file_path.parent().unwrap()).unwrap();
        fs::write(&file_path, "{}").unwrap();

        let opened_file_path =
            open_file_path_in_default_application_with_launcher(&temporary_working_directory, Path::new("captures/manifest.json"), |resolved_file_path| {
                assert_eq!(resolved_file_path, file_path.as_path());
                Ok(())
            })
            .unwrap();

        assert_eq!(opened_file_path, file_path);

        fs::remove_dir_all(&temporary_working_directory).unwrap();
    }

    #[test]
    fn open_file_path_in_default_application_rejects_missing_files() {
        let temporary_working_directory = create_temporary_working_directory("open-missing-file");
        let missing_file_path = temporary_working_directory
            .join("captures")
            .join("missing.json");

        let error =
            open_file_path_in_default_application_with_launcher(&temporary_working_directory, missing_file_path.as_path(), |_resolved_file_path| Ok(()))
                .unwrap_err();

        assert_eq!(
            error.message(),
            format!(
                "platform-browser-launch could not open the file '{}' because it does not exist",
                missing_file_path.display()
            )
        );

        fs::remove_dir_all(&temporary_working_directory).unwrap();
    }

    #[test]
    fn open_file_path_in_default_application_propagates_launch_errors() {
        let temporary_working_directory = create_temporary_working_directory("open-file-launch-error");
        let file_path = temporary_working_directory
            .join("captures")
            .join("manifest.json");
        fs::create_dir_all(file_path.parent().unwrap()).unwrap();
        fs::write(&file_path, "{}").unwrap();

        let error = open_file_path_in_default_application_with_launcher(&temporary_working_directory, file_path.as_path(), |_resolved_file_path| {
            Err(DolrusError::new("application launch failed"))
        })
        .unwrap_err();

        assert_eq!(error.message(), "application launch failed");

        fs::remove_dir_all(&temporary_working_directory).unwrap();
    }

    fn create_temporary_working_directory(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_working_directory =
            std::env::temp_dir().join(format!("dolrus-platform-browser-launch-{test_name}-{}-{unique_suffix}", std::process::id()));

        if temporary_working_directory.exists() {
            fs::remove_dir_all(&temporary_working_directory).unwrap();
        }

        fs::create_dir_all(&temporary_working_directory).unwrap();

        temporary_working_directory
    }
}
