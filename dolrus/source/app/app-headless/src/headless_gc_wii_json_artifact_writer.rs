use std::fs;
use std::path::Path;

use common_errors::DolrusError;
use serde::Serialize;

pub(crate) fn maybe_write_json_artifact<Artifact>(
    artifact_file_path: Option<&str>,
    output_label: &str,
    artifact_description: &str,
    artifact: &Artifact,
) -> Result<String, DolrusError>
where
    Artifact: Serialize,
{
    let Some(artifact_file_path) = artifact_file_path else {
        return Ok(String::new());
    };

    let artifact_output_path = Path::new(artifact_file_path);
    if let Some(parent_directory) = artifact_output_path.parent()
        && !parent_directory.as_os_str().is_empty()
    {
        fs::create_dir_all(parent_directory).map_err(|error| {
            DolrusError::new(format!(
                "app-headless could not create {artifact_description} directory '{}': {error}",
                parent_directory.display()
            ))
        })?;
    }

    let artifact_json = serde_json::to_string_pretty(artifact)
        .map_err(|error| DolrusError::new(format!("app-headless could not serialize {artifact_description}: {error}")))?;
    fs::write(artifact_output_path, artifact_json).map_err(|error| {
        DolrusError::new(format!(
            "app-headless could not write {artifact_description} file '{}': {error}",
            artifact_file_path
        ))
    })?;

    Ok(format!("\n{output_label} path={} format=json", artifact_output_path.display()))
}
