use std::path::{Component, Path, PathBuf};

pub(crate) fn restore_gc_wii_file_path(
    persisted_file_path: Option<PathBuf>,
    repository_root: Option<&Path>,
) -> Option<PathBuf> {
    let persisted_file_path = persisted_file_path?;
    if persisted_file_path.is_file() {
        return Some(persisted_file_path);
    }

    let repository_root = repository_root?;
    recover_gc_wii_path_from_repo_suffix(persisted_file_path.as_path(), repository_root, Path::is_file)
}

pub(crate) fn restore_gc_wii_directory_path(
    persisted_directory_path: Option<PathBuf>,
    repository_root: Option<&Path>,
) -> Option<PathBuf> {
    let persisted_directory_path = persisted_directory_path?;
    if persisted_directory_path.is_dir() {
        return Some(persisted_directory_path);
    }

    let repository_root = repository_root?;
    recover_gc_wii_path_from_repo_suffix(persisted_directory_path.as_path(), repository_root, Path::is_dir)
}

pub(crate) fn restore_first_gc_wii_file_path<'path>(
    persisted_file_paths: impl IntoIterator<Item = &'path Path>,
    repository_root: Option<&Path>,
) -> Option<PathBuf> {
    for persisted_file_path in persisted_file_paths {
        if let Some(restored_file_path) = restore_gc_wii_file_path(Some(persisted_file_path.to_path_buf()), repository_root) {
            return Some(restored_file_path);
        }
    }

    None
}

pub(crate) fn normalize_gc_wii_file_path(
    file_path: &Path,
    repository_root: Option<&Path>,
) -> PathBuf {
    restore_gc_wii_file_path(Some(file_path.to_path_buf()), repository_root).unwrap_or_else(|| file_path.to_path_buf())
}

pub(crate) fn normalize_optional_gc_wii_file_path(
    file_path: Option<&Path>,
    repository_root: Option<&Path>,
) -> Option<PathBuf> {
    file_path.map(|file_path| normalize_gc_wii_file_path(file_path, repository_root))
}

pub(crate) fn normalize_gc_wii_directory_path(
    directory_path: &Path,
    repository_root: Option<&Path>,
) -> PathBuf {
    restore_gc_wii_directory_path(Some(directory_path.to_path_buf()), repository_root).unwrap_or_else(|| directory_path.to_path_buf())
}

fn recover_gc_wii_path_from_repo_suffix<PathMatcher>(
    persisted_path: &Path,
    repository_root: &Path,
    path_matcher: PathMatcher,
) -> Option<PathBuf>
where
    PathMatcher: Fn(&Path) -> bool,
{
    let normal_components = persisted_path
        .components()
        .filter_map(|component| match component {
            Component::Normal(component_name) => Some(component_name),
            _ => None,
        })
        .collect::<Vec<_>>();

    for suffix_start_index in 0..normal_components.len() {
        let mut relative_candidate_path = PathBuf::new();
        for component_name in &normal_components[suffix_start_index..] {
            relative_candidate_path.push(component_name);
        }

        let recovered_path = repository_root.join(relative_candidate_path);
        if path_matcher(&recovered_path) {
            return Some(recovered_path);
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{
        normalize_gc_wii_file_path, normalize_optional_gc_wii_file_path, restore_first_gc_wii_file_path, restore_gc_wii_directory_path,
        restore_gc_wii_file_path,
    };

    #[test]
    fn restore_gc_wii_file_path_prefers_an_existing_path() {
        let temporary_directory = create_temporary_directory("restore-existing-path");
        let existing_file_path = temporary_directory.join("Mario Galaxy.iso");
        fs::write(&existing_file_path, [0x00; 32]).unwrap();

        let restored_file_path = restore_gc_wii_file_path(Some(existing_file_path.clone()), Some(temporary_directory.as_path()));

        assert_eq!(restored_file_path, Some(existing_file_path));

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    #[test]
    fn restore_gc_wii_file_path_recovers_a_stale_repo_relative_path() {
        let temporary_repository_root = create_temporary_repository_layout("restore-stale-repo-path");
        let recovered_file_path = temporary_repository_root.join("discs").join("Mario Galaxy.iso");
        fs::create_dir_all(recovered_file_path.parent().unwrap()).unwrap();
        fs::write(&recovered_file_path, [0x00; 32]).unwrap();

        let restored_file_path = restore_gc_wii_file_path(
            Some(PathBuf::from("X:/old-root/discs/Mario Galaxy.iso")),
            Some(temporary_repository_root.as_path()),
        );

        assert_eq!(restored_file_path, Some(recovered_file_path));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn restore_gc_wii_directory_path_prefers_an_existing_directory() {
        let temporary_directory = create_temporary_directory("restore-existing-directory");
        let existing_directory_path = temporary_directory.join("captures");
        fs::create_dir_all(&existing_directory_path).unwrap();

        let restored_directory_path = restore_gc_wii_directory_path(Some(existing_directory_path.clone()), Some(temporary_directory.as_path()));

        assert_eq!(restored_directory_path, Some(existing_directory_path));

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    #[test]
    fn restore_gc_wii_directory_path_recovers_a_stale_repo_relative_directory() {
        let temporary_repository_root = create_temporary_repository_layout("restore-stale-repo-directory");
        let recovered_directory_path = temporary_repository_root
            .join("captures")
            .join("app-desktop-gc-wii-disc-diagnostics");
        fs::create_dir_all(&recovered_directory_path).unwrap();

        let restored_directory_path = restore_gc_wii_directory_path(
            Some(PathBuf::from("X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics")),
            Some(temporary_repository_root.as_path()),
        );

        assert_eq!(restored_directory_path, Some(recovered_directory_path));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn restore_first_gc_wii_file_path_tries_multiple_candidates() {
        let temporary_repository_root = create_temporary_repository_layout("restore-multiple-candidates");
        let recovered_file_path = temporary_repository_root.join("bios").join("gc-ipl.bin");
        fs::create_dir_all(recovered_file_path.parent().unwrap()).unwrap();
        fs::write(&recovered_file_path, [0x11; 32]).unwrap();

        let restored_file_path = restore_first_gc_wii_file_path(
            [
                Path::new("X:/other-root/Missing.bin"),
                Path::new("X:/old-root/bios/gc-ipl.bin"),
            ],
            Some(temporary_repository_root.as_path()),
        );

        assert_eq!(restored_file_path, Some(recovered_file_path));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn normalize_gc_wii_file_path_leaves_unrelated_same_name_paths_distinct() {
        let temporary_repository_root = create_temporary_repository_layout("normalize-unrelated-same-name");
        let current_disc_file_path = temporary_repository_root.join("discs").join("Mario Galaxy.iso");
        fs::write(&current_disc_file_path, [0x00; 32]).unwrap();

        let normalized_manifest_path = normalize_gc_wii_file_path(Path::new("X:/archive/Mario Galaxy.iso"), Some(temporary_repository_root.as_path()));

        assert_eq!(normalized_manifest_path, PathBuf::from("X:/archive/Mario Galaxy.iso"));
        assert_ne!(normalized_manifest_path, current_disc_file_path);

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn normalize_optional_gc_wii_file_path_recovers_stale_repo_relative_optional_paths() {
        let temporary_repository_root = create_temporary_repository_layout("normalize-optional-path");
        let recovered_file_path = temporary_repository_root.join("bios").join("gc-ipl.bin");
        fs::create_dir_all(recovered_file_path.parent().unwrap()).unwrap();
        fs::write(&recovered_file_path, [0x11; 32]).unwrap();

        let normalized_file_path =
            normalize_optional_gc_wii_file_path(Some(Path::new("X:/old-root/bios/gc-ipl.bin")), Some(temporary_repository_root.as_path()));

        assert_eq!(normalized_file_path, Some(recovered_file_path));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    fn create_temporary_directory(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_directory = std::env::temp_dir().join(format!(
            "dolrus-app-desktop-gc-wii-path-recovery-{test_name}-{}-{unique_suffix}",
            std::process::id()
        ));

        if temporary_directory.exists() {
            fs::remove_dir_all(&temporary_directory).unwrap();
        }

        fs::create_dir_all(&temporary_directory).unwrap();
        temporary_directory
    }

    fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root = std::env::temp_dir().join(format!(
            "dolrus-app-desktop-gc-wii-path-recovery-repo-{test_name}-{}-{unique_suffix}",
            std::process::id()
        ));

        if temporary_repository_root.exists() {
            fs::remove_dir_all(&temporary_repository_root).unwrap();
        }

        fs::create_dir_all(temporary_repository_root.join("discs")).unwrap();
        fs::create_dir_all(temporary_repository_root.join("bios")).unwrap();
        fs::create_dir_all(temporary_repository_root.join("captures")).unwrap();

        temporary_repository_root
    }
}
