use std::fs;
use std::path::{Path, PathBuf};

use common_errors::DolrusError;

const CALLER_LABEL_HEADLESS: &str = "app-headless";
const CALLER_LABEL_GAME_LIBRARY: &str = "app-gc-wii-game-library";
const GAME_LIBRARY_DIRECTORY_NAME: &str = "game_library";
const MAX_AMBIGUOUS_MATCH_NAMES: usize = 5;
const GC_WII_DISC_FILE_EXTENSIONS: [&str; 4] = ["iso", "gcm", "wbfs", "ciso"];

pub fn resolve_game_library_gc_wii_disc_query(
    working_directory: &Path,
    disc_query: &str,
    flag: &str,
) -> Result<String, DolrusError> {
    let gc_wii_game_library_directory = resolve_gc_wii_game_library_directory(working_directory, CALLER_LABEL_HEADLESS, flag)?;
    let disc_query = disc_query.trim();
    if disc_query.is_empty() {
        return Err(DolrusError::new(format!("{CALLER_LABEL_HEADLESS} expected a disc query after {flag}")));
    }

    let available_disc_paths = list_game_library_gc_wii_disc_paths_in_directory(&gc_wii_game_library_directory, CALLER_LABEL_HEADLESS)?;
    let exact_matches = collect_matching_disc_paths(&available_disc_paths, disc_query, |file_name, query| file_name.eq_ignore_ascii_case(query));
    if exact_matches.len() == 1 {
        return Ok(exact_matches[0].display().to_string());
    }
    if exact_matches.len() > 1 {
        return Err(build_ambiguous_game_library_disc_error(disc_query, &exact_matches));
    }

    let lowercased_query = disc_query.to_ascii_lowercase();
    let substring_matches = collect_matching_disc_paths(&available_disc_paths, &lowercased_query, |file_name, lowered_query| {
        file_name.to_ascii_lowercase().contains(lowered_query)
    });
    if substring_matches.len() == 1 {
        return Ok(substring_matches[0].display().to_string());
    }
    if substring_matches.is_empty() {
        return Err(DolrusError::new(format!(
            "{CALLER_LABEL_HEADLESS} could not resolve a repo game-library GC/Wii disc image from query '{disc_query}' under '{}'",
            gc_wii_game_library_directory.display(),
        )));
    }

    Err(build_ambiguous_game_library_disc_error(disc_query, &substring_matches))
}

pub fn list_game_library_gc_wii_disc_paths(working_directory: &Path) -> Result<Vec<PathBuf>, DolrusError> {
    let gc_wii_game_library_directory =
        resolve_gc_wii_game_library_directory(working_directory, CALLER_LABEL_GAME_LIBRARY, "while listing repo game-library GC/Wii discs")?;
    list_game_library_gc_wii_disc_paths_in_directory(&gc_wii_game_library_directory, CALLER_LABEL_GAME_LIBRARY)
}

fn resolve_gc_wii_game_library_directory(
    working_directory: &Path,
    caller_label: &str,
    flag: &str,
) -> Result<PathBuf, DolrusError> {
    let gc_wii_game_library_directory = discover_repository_root(working_directory, caller_label, flag)?.join(GAME_LIBRARY_DIRECTORY_NAME);
    if !gc_wii_game_library_directory.is_dir() {
        return Err(DolrusError::new(format!(
            "{caller_label} could not find the repo game-library GC/Wii directory at '{}' while resolving {flag}",
            gc_wii_game_library_directory.display()
        )));
    }

    Ok(gc_wii_game_library_directory)
}

fn discover_repository_root(
    working_directory: &Path,
    caller_label: &str,
    flag: &str,
) -> Result<PathBuf, DolrusError> {
    if let Some(repository_root) =
        discover_repository_root_from_search_roots(std::iter::once(working_directory).chain(current_executable_directory().as_deref()))
    {
        return Ok(repository_root);
    }

    Err(DolrusError::new(format!(
        "{caller_label} could not find the repo root while resolving {flag} from '{}'",
        working_directory.display()
    )))
}

fn current_executable_directory() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|current_executable_path| current_executable_path.parent().map(Path::to_path_buf))
}

fn discover_repository_root_from_search_roots<'path>(search_roots: impl IntoIterator<Item = &'path Path>) -> Option<PathBuf> {
    for search_root in search_roots {
        for candidate_directory in search_root.ancestors() {
            let agents_file_path = candidate_directory.join("AGENTS.md");
            let workspace_directory = candidate_directory.join("dolrus");
            if agents_file_path.is_file() && workspace_directory.is_dir() {
                return Some(candidate_directory.to_path_buf());
            }
        }
    }

    None
}

fn list_game_library_gc_wii_disc_paths_in_directory(
    gc_wii_game_library_directory: &Path,
    caller_label: &str,
) -> Result<Vec<PathBuf>, DolrusError> {
    let mut disc_paths = fs::read_dir(gc_wii_game_library_directory)
        .map_err(|error| {
            DolrusError::new(format!(
                "{caller_label} could not read the repo game-library GC/Wii directory '{}': {error}",
                gc_wii_game_library_directory.display()
            ))
        })?
        .filter_map(|directory_entry_result| directory_entry_result.ok())
        .map(|directory_entry| directory_entry.path())
        .filter(|entry_path| {
            entry_path.is_file()
                && entry_path
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(|extension| {
                        GC_WII_DISC_FILE_EXTENSIONS
                            .iter()
                            .any(|candidate_extension| extension.eq_ignore_ascii_case(candidate_extension))
                    })
        })
        .collect::<Vec<_>>();

    disc_paths.sort_by(|left_path, right_path| left_path.file_name().cmp(&right_path.file_name()));
    Ok(disc_paths)
}

fn collect_matching_disc_paths<Matcher>(
    available_disc_paths: &[PathBuf],
    query: &str,
    matcher: Matcher,
) -> Vec<PathBuf>
where
    Matcher: Fn(&str, &str) -> bool,
{
    available_disc_paths
        .iter()
        .filter_map(|disc_path| {
            let disc_file_name = disc_path.file_name()?.to_str()?;
            matcher(disc_file_name, query).then_some(disc_path.clone())
        })
        .collect()
}

fn build_ambiguous_game_library_disc_error(
    disc_query: &str,
    matching_disc_paths: &[PathBuf],
) -> DolrusError {
    let matching_names = matching_disc_paths
        .iter()
        .take(MAX_AMBIGUOUS_MATCH_NAMES)
        .filter_map(|disc_path| disc_path.file_name())
        .map(|file_name| format!("'{}'", file_name.to_string_lossy()))
        .collect::<Vec<_>>();
    let remaining_match_count = matching_disc_paths
        .len()
        .saturating_sub(MAX_AMBIGUOUS_MATCH_NAMES);
    let remaining_match_suffix = if remaining_match_count == 0 {
        String::new()
    } else {
        format!(" and {remaining_match_count} more")
    };

    DolrusError::new(format!(
        "{CALLER_LABEL_HEADLESS} found multiple repo game-library GC/Wii disc image matches from query '{disc_query}': {}{}",
        matching_names.join(", "),
        remaining_match_suffix
    ))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{
        CALLER_LABEL_GAME_LIBRARY, discover_repository_root_from_search_roots, list_game_library_gc_wii_disc_paths,
        list_game_library_gc_wii_disc_paths_in_directory, resolve_game_library_gc_wii_disc_query,
    };

    #[test]
    fn resolves_unique_repo_game_library_gc_wii_disc_queries_from_a_nested_working_directory() {
        let temporary_repository_root = create_temporary_repository_layout("disc-resolution");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gc_wii_game_library_directory = temporary_repository_root.join("game_library");
        let unique_disc_file_path = gc_wii_game_library_directory.join("Super Mario Galaxy.iso");
        let other_disc_file_path = gc_wii_game_library_directory.join("Wind Waker.gcm");

        fs::write(&unique_disc_file_path, [0x5A; 32]).unwrap();
        fs::write(&other_disc_file_path, [0xA5; 32]).unwrap();

        let resolved_disc_file_path = resolve_game_library_gc_wii_disc_query(&nested_working_directory, "galaxy", "--game-library-gc-wii-disc").unwrap();

        assert_eq!(resolved_disc_file_path, unique_disc_file_path.display().to_string());

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn rejects_ambiguous_repo_game_library_gc_wii_disc_queries() {
        let temporary_repository_root = create_temporary_repository_layout("disc-ambiguous");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gc_wii_game_library_directory = temporary_repository_root.join("game_library");

        fs::write(gc_wii_game_library_directory.join("Resident Evil 4.iso"), [0x5A; 32]).unwrap();
        fs::write(gc_wii_game_library_directory.join("Resident Evil Zero.gcm"), [0xA5; 32]).unwrap();

        let resolution_error = resolve_game_library_gc_wii_disc_query(&nested_working_directory, "resident evil", "--game-library-gc-wii-disc").unwrap_err();

        assert_eq!(
            resolution_error.message(),
            "app-headless found multiple repo game-library GC/Wii disc image matches from query 'resident evil': 'Resident Evil 4.iso', 'Resident Evil Zero.gcm'"
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn lists_supported_gc_wii_disc_extensions_only() {
        let temporary_repository_root = create_temporary_repository_layout("disc-listing");
        let gc_wii_game_library_directory = temporary_repository_root.join("game_library");

        fs::write(gc_wii_game_library_directory.join("Animal Crossing.iso"), [0x11; 32]).unwrap();
        fs::write(gc_wii_game_library_directory.join("F-Zero GX.gcm"), [0x22; 32]).unwrap();
        fs::write(gc_wii_game_library_directory.join("Metroid Prime.wbfs"), [0x33; 32]).unwrap();
        fs::write(gc_wii_game_library_directory.join("Pikmin.ciso"), [0x44; 32]).unwrap();
        fs::write(gc_wii_game_library_directory.join("README.txt"), [0x55; 32]).unwrap();

        let disc_paths = list_game_library_gc_wii_disc_paths_in_directory(&gc_wii_game_library_directory, CALLER_LABEL_GAME_LIBRARY).unwrap();

        assert_eq!(disc_paths.len(), 4);
        assert_eq!(disc_paths[0], gc_wii_game_library_directory.join("Animal Crossing.iso"));
        assert_eq!(disc_paths[1], gc_wii_game_library_directory.join("F-Zero GX.gcm"));
        assert_eq!(disc_paths[2], gc_wii_game_library_directory.join("Metroid Prime.wbfs"));
        assert_eq!(disc_paths[3], gc_wii_game_library_directory.join("Pikmin.ciso"));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn lists_repo_game_library_gc_wii_disc_paths_from_a_nested_working_directory() {
        let temporary_repository_root = create_temporary_repository_layout("disc-listing-from-working-directory");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gc_wii_game_library_directory = temporary_repository_root.join("game_library");

        fs::write(gc_wii_game_library_directory.join("Animal Crossing.iso"), [0x11; 32]).unwrap();
        fs::write(gc_wii_game_library_directory.join("F-Zero GX.gcm"), [0x22; 32]).unwrap();

        let disc_paths = list_game_library_gc_wii_disc_paths(&nested_working_directory).unwrap();

        assert_eq!(
            disc_paths,
            vec![
                gc_wii_game_library_directory.join("Animal Crossing.iso"),
                gc_wii_game_library_directory.join("F-Zero GX.gcm"),
            ]
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn discovers_the_repository_root_from_an_additional_executable_search_root() {
        let temporary_repository_root = create_temporary_repository_layout("repo-root-fallback");
        let isolated_working_directory = temporary_repository_root
            .parent()
            .unwrap()
            .join("dolrus-app-gc-wii-game-library-outside-repo");
        let executable_directory = temporary_repository_root
            .join("dolrus")
            .join("target")
            .join("debug");

        fs::create_dir_all(&isolated_working_directory).unwrap();
        fs::create_dir_all(&executable_directory).unwrap();

        let repository_root = discover_repository_root_from_search_roots([
            isolated_working_directory.as_path(),
            executable_directory.as_path(),
        ])
        .unwrap();

        assert_eq!(repository_root, temporary_repository_root);

        fs::remove_dir_all(&isolated_working_directory).unwrap();
        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root = std::env::temp_dir().join(format!("dolrus-app-gc-wii-game-library-{test_name}-{}-{unique_suffix}", std::process::id()));

        if temporary_repository_root.exists() {
            fs::remove_dir_all(&temporary_repository_root).unwrap();
        }

        fs::create_dir_all(temporary_repository_root.join("game_library")).unwrap();
        fs::create_dir_all(temporary_repository_root.join("dolrus").join("source")).unwrap();
        fs::create_dir_all(
            temporary_repository_root
                .join("dolrus")
                .join("target")
                .join("debug"),
        )
        .unwrap();
        fs::write(temporary_repository_root.join("AGENTS.md"), "# test").unwrap();

        temporary_repository_root
    }
}
