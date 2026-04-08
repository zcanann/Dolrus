use std::path::{Path, PathBuf};
use std::process::Command;

use common_errors::DolrusError;

const CALLER_LABEL_PLATFORM_BROWSER_LAUNCH: &str = "platform-browser-launch";

pub fn open_html_viewer_file_path_in_default_browser(
    working_directory: &Path,
    html_viewer_file_path: &Path,
) -> Result<PathBuf, DolrusError> {
    open_html_viewer_file_path_in_default_browser_with_launcher(working_directory, html_viewer_file_path, launch_html_viewer_file_path_in_default_browser)
}

fn open_html_viewer_file_path_in_default_browser_with_launcher<BrowserLauncher>(
    working_directory: &Path,
    html_viewer_file_path: &Path,
    browser_launcher: BrowserLauncher,
) -> Result<PathBuf, DolrusError>
where
    BrowserLauncher: FnOnce(&Path) -> Result<(), DolrusError>,
{
    let resolved_html_viewer_file_path = resolve_html_viewer_file_path(working_directory, html_viewer_file_path)?;
    browser_launcher(&resolved_html_viewer_file_path)?;
    Ok(resolved_html_viewer_file_path)
}

fn resolve_html_viewer_file_path(
    working_directory: &Path,
    html_viewer_file_path: &Path,
) -> Result<PathBuf, DolrusError> {
    let resolved_html_viewer_file_path = if html_viewer_file_path.is_absolute() {
        html_viewer_file_path.to_path_buf()
    } else {
        working_directory.join(html_viewer_file_path)
    };

    if !resolved_html_viewer_file_path.is_file() {
        return Err(DolrusError::new(format!(
            "{CALLER_LABEL_PLATFORM_BROWSER_LAUNCH} could not open the HTML viewer file '{}' because it does not exist",
            resolved_html_viewer_file_path.display(),
        )));
    }

    Ok(resolved_html_viewer_file_path)
}

#[cfg(target_os = "windows")]
fn launch_html_viewer_file_path_in_default_browser(html_viewer_file_path: &Path) -> Result<(), DolrusError> {
    run_browser_launch_command("cmd", &["/C", "start", ""], html_viewer_file_path)
}

#[cfg(target_os = "macos")]
fn launch_html_viewer_file_path_in_default_browser(html_viewer_file_path: &Path) -> Result<(), DolrusError> {
    run_browser_launch_command("open", &[], html_viewer_file_path)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn launch_html_viewer_file_path_in_default_browser(html_viewer_file_path: &Path) -> Result<(), DolrusError> {
    run_browser_launch_command("xdg-open", &[], html_viewer_file_path)
}

fn run_browser_launch_command(
    command_program: &str,
    command_arguments: &[&str],
    html_viewer_file_path: &Path,
) -> Result<(), DolrusError> {
    let command_output = Command::new(command_program)
        .args(command_arguments)
        .arg(html_viewer_file_path)
        .output()
        .map_err(|error| {
            DolrusError::new(format!(
                "{CALLER_LABEL_PLATFORM_BROWSER_LAUNCH} could not launch the HTML viewer file '{}' through '{command_program}': {error}",
                html_viewer_file_path.display(),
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
            "{CALLER_LABEL_PLATFORM_BROWSER_LAUNCH} could not open the HTML viewer file '{}' through '{command_program}' because the command failed with {exit_status}: {failure_details}",
            html_viewer_file_path.display(),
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

    use super::open_html_viewer_file_path_in_default_browser_with_launcher;

    #[test]
    fn open_html_viewer_file_path_in_default_browser_resolves_relative_paths_from_the_working_directory() {
        let temporary_working_directory = create_temporary_working_directory("open-relative-html-viewer");
        let html_viewer_file_path = temporary_working_directory.join("captures").join("viewer.html");
        fs::create_dir_all(html_viewer_file_path.parent().unwrap()).unwrap();
        fs::write(&html_viewer_file_path, "<html></html>").unwrap();

        let opened_html_viewer_file_path = open_html_viewer_file_path_in_default_browser_with_launcher(
            &temporary_working_directory,
            Path::new("captures/viewer.html"),
            |resolved_html_viewer_file_path| {
                assert_eq!(resolved_html_viewer_file_path, html_viewer_file_path.as_path());
                Ok(())
            },
        )
        .unwrap();

        assert_eq!(opened_html_viewer_file_path, html_viewer_file_path);

        fs::remove_dir_all(&temporary_working_directory).unwrap();
    }

    #[test]
    fn open_html_viewer_file_path_in_default_browser_rejects_missing_files() {
        let temporary_working_directory = create_temporary_working_directory("open-missing-html-viewer");
        let missing_html_viewer_file_path = temporary_working_directory
            .join("captures")
            .join("missing.html");

        let error = open_html_viewer_file_path_in_default_browser_with_launcher(
            &temporary_working_directory,
            missing_html_viewer_file_path.as_path(),
            |_resolved_html_viewer_file_path| Ok(()),
        )
        .unwrap_err();

        assert_eq!(
            error.message(),
            format!(
                "platform-browser-launch could not open the HTML viewer file '{}' because it does not exist",
                missing_html_viewer_file_path.display()
            )
        );

        fs::remove_dir_all(&temporary_working_directory).unwrap();
    }

    #[test]
    fn open_html_viewer_file_path_in_default_browser_propagates_browser_launch_errors() {
        let temporary_working_directory = create_temporary_working_directory("open-html-viewer-launch-error");
        let html_viewer_file_path = temporary_working_directory.join("captures").join("viewer.html");
        fs::create_dir_all(html_viewer_file_path.parent().unwrap()).unwrap();
        fs::write(&html_viewer_file_path, "<html></html>").unwrap();

        let error = open_html_viewer_file_path_in_default_browser_with_launcher(
            &temporary_working_directory,
            html_viewer_file_path.as_path(),
            |_resolved_html_viewer_file_path| Err(DolrusError::new("browser launch failed")),
        )
        .unwrap_err();

        assert_eq!(error.message(), "browser launch failed");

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
