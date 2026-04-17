use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

use crate::{AppDesktopGbaConsoleLaunchPlan, AppDesktopGbaLaunchPlan};

const GAME_LIBRARY_DIRECTORY_NAME: &str = "game_library";
const GBA_DIRECTORY_NAME: &str = "gba";
const GBA_BIOS_FILE_NAME: &str = "gba_bios.bin";
const CAPTURES_DIRECTORY_NAME: &str = "captures";

pub(crate) fn restore_gba_file_path(
    persisted_file_path: Option<PathBuf>,
    repository_root: Option<&Path>,
) -> Option<PathBuf> {
    let persisted_file_path = persisted_file_path?;
    if persisted_file_path.is_file() {
        return Some(persisted_file_path);
    }

    let normalized_file_path = normalize_gba_file_path(persisted_file_path.as_path(), repository_root);
    normalized_file_path.is_file().then_some(normalized_file_path)
}

pub(crate) fn normalize_gba_file_path(
    file_path: &Path,
    repository_root: Option<&Path>,
) -> PathBuf {
    if file_path.is_file() {
        return file_path.to_path_buf();
    }

    normalize_repo_managed_gba_path(file_path, repository_root).unwrap_or_else(|| file_path.to_path_buf())
}

pub(crate) fn normalize_optional_gba_file_path(
    file_path: Option<&Path>,
    repository_root: Option<&Path>,
) -> Option<PathBuf> {
    file_path.map(|file_path| normalize_gba_file_path(file_path, repository_root))
}

pub(crate) fn normalize_gba_launch_plan(
    launch_plan: &AppDesktopGbaLaunchPlan,
    repository_root: Option<&Path>,
) -> AppDesktopGbaLaunchPlan {
    AppDesktopGbaLaunchPlan {
        console_launch_plans: launch_plan
            .console_launch_plans()
            .iter()
            .map(|console_launch_plan| {
                let normalized_cartridge_rom_file_path = normalize_gba_file_path(console_launch_plan.cartridge_rom_file_path(), repository_root);
                let normalized_cartridge_save_file_path = console_launch_plan
                    .cartridge_save_file_path()
                    .and_then(|cartridge_save_file_path| restore_gba_file_path(Some(cartridge_save_file_path.to_path_buf()), repository_root));

                AppDesktopGbaConsoleLaunchPlan {
                    console_index: console_launch_plan.console_index(),
                    bios_file_path: console_launch_plan
                        .bios_file_path()
                        .and_then(|bios_file_path| restore_gba_file_path(Some(bios_file_path.to_path_buf()), repository_root)),
                    cartridge_rom_file_path: normalized_cartridge_rom_file_path.clone(),
                    cartridge_save_file_path: normalized_cartridge_save_file_path,
                    cartridge_save_output_file_path: normalized_cartridge_rom_file_path.with_extension("sav"),
                }
            })
            .collect(),
        render_output_kind: launch_plan.render_output_kind(),
        render_output_file_path: normalize_gba_file_path(launch_plan.render_output_file_path(), repository_root),
        bitmap_output_file_path: launch_plan
            .bitmap_output_file_path
            .as_deref()
            .map(|bitmap_output_file_path| normalize_gba_file_path(bitmap_output_file_path, repository_root)),
    }
}

fn normalize_repo_managed_gba_path(
    file_path: &Path,
    repository_root: Option<&Path>,
) -> Option<PathBuf> {
    let repository_root = repository_root?;
    let normal_components = file_path
        .components()
        .filter_map(|component| match component {
            Component::Normal(component_name) => Some(component_name),
            _ => None,
        })
        .collect::<Vec<_>>();

    let mut component_index = 0usize;
    while component_index < normal_components.len() {
        let component_name = normal_components[component_index];
        if component_name == OsStr::new(GAME_LIBRARY_DIRECTORY_NAME) {
            if let Some(next_component_name) = normal_components.get(component_index + 1) {
                if *next_component_name == OsStr::new(GBA_DIRECTORY_NAME) || *next_component_name == OsStr::new(GBA_BIOS_FILE_NAME) {
                    return Some(join_component_suffix(repository_root, &normal_components[component_index..]));
                }
            }
        }

        if component_name == OsStr::new(CAPTURES_DIRECTORY_NAME) {
            return Some(join_component_suffix(repository_root, &normal_components[component_index..]));
        }

        component_index += 1;
    }

    None
}

fn join_component_suffix(
    repository_root: &Path,
    suffix_components: &[&OsStr],
) -> PathBuf {
    let mut recovered_path = repository_root.to_path_buf();
    for component_name in suffix_components {
        recovered_path.push(component_name);
    }

    recovered_path
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{normalize_gba_file_path, normalize_gba_launch_plan, restore_gba_file_path};
    use crate::{AppDesktopGbaConsoleLaunchPlan, AppDesktopGbaLaunchPlan, AppDesktopGbaRenderOutputKind};

    #[test]
    fn restore_gba_file_path_prefers_an_existing_path() {
        let temporary_directory = create_temporary_directory("restore-existing-path");
        let existing_file_path = temporary_directory.join("Golden Sun.gba");
        fs::write(&existing_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let restored_file_path = restore_gba_file_path(Some(existing_file_path.clone()), Some(temporary_directory.as_path()));

        assert_eq!(restored_file_path, Some(existing_file_path));

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    #[test]
    fn restore_gba_file_path_recovers_a_stale_repo_relative_rom_path() {
        let temporary_repository_root = create_temporary_repository_layout("restore-stale-rom-path");
        let recovered_rom_file_path = temporary_repository_root
            .join("game_library")
            .join("gba")
            .join("Golden Sun.gba");
        fs::write(&recovered_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let restored_file_path = restore_gba_file_path(
            Some(PathBuf::from("X:/old-root/game_library/gba/Golden Sun.gba")),
            Some(temporary_repository_root.as_path()),
        );

        assert_eq!(restored_file_path, Some(recovered_rom_file_path));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn normalize_gba_file_path_recovers_repo_capture_targets_even_when_the_artifact_is_missing() {
        let temporary_repository_root = create_temporary_repository_layout("normalize-missing-capture");

        let normalized_file_path = normalize_gba_file_path(
            Path::new("X:/old-root/captures/app-desktop-gba-session.bmp"),
            Some(temporary_repository_root.as_path()),
        );

        assert_eq!(
            normalized_file_path,
            temporary_repository_root
                .join("captures")
                .join("app-desktop-gba-session.bmp")
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn normalize_gba_launch_plan_recovers_repo_relative_media_and_output_paths() {
        let temporary_repository_root = create_temporary_repository_layout("normalize-launch-plan");
        let recovered_bios_file_path = temporary_repository_root
            .join("game_library")
            .join("gba_bios.bin");
        let recovered_rom_file_path = temporary_repository_root
            .join("game_library")
            .join("gba")
            .join("Golden Sun.gba");
        let recovered_save_file_path = temporary_repository_root
            .join("game_library")
            .join("gba")
            .join("Golden Sun.sav");

        fs::write(&recovered_bios_file_path, [0u8; 16]).unwrap();
        fs::write(&recovered_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
        fs::write(&recovered_save_file_path, [0x5A; 32]).unwrap();

        let normalized_launch_plan = normalize_gba_launch_plan(
            &AppDesktopGbaLaunchPlan {
                console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                    console_index: 0,
                    bios_file_path: Some(PathBuf::from("X:/old-root/game_library/gba_bios.bin")),
                    cartridge_rom_file_path: PathBuf::from("X:/old-root/game_library/gba/Golden Sun.gba"),
                    cartridge_save_file_path: Some(PathBuf::from("X:/old-root/game_library/gba/Golden Sun.sav")),
                    cartridge_save_output_file_path: PathBuf::from("X:/old-root/game_library/gba/Golden Sun.sav"),
                }],
                render_output_kind: AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture,
                render_output_file_path: PathBuf::from("X:/old-root/captures/app-desktop-gba-session.html"),
                bitmap_output_file_path: Some(PathBuf::from("X:/old-root/captures/app-desktop-gba-session.bmp")),
            },
            Some(temporary_repository_root.as_path()),
        );

        assert_eq!(
            normalized_launch_plan.console_launch_plans()[0].bios_file_path(),
            Some(recovered_bios_file_path.as_path())
        );
        assert_eq!(
            normalized_launch_plan.console_launch_plans()[0].cartridge_rom_file_path(),
            recovered_rom_file_path.as_path()
        );
        assert_eq!(
            normalized_launch_plan.console_launch_plans()[0].cartridge_save_file_path(),
            Some(recovered_save_file_path.as_path())
        );
        assert_eq!(
            normalized_launch_plan.console_launch_plans()[0].cartridge_save_output_file_path(),
            recovered_save_file_path.as_path()
        );
        assert_eq!(
            normalized_launch_plan.render_output_file_path(),
            temporary_repository_root
                .join("captures")
                .join("app-desktop-gba-session.html")
                .as_path()
        );
        assert_eq!(
            normalized_launch_plan.bitmap_output_file_path(),
            Some(
                temporary_repository_root
                    .join("captures")
                    .join("app-desktop-gba-session.bmp")
                    .as_path()
            )
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    fn create_temporary_directory(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_directory = std::env::temp_dir().join(format!(
            "dolrus-app-desktop-gba-path-recovery-{test_name}-{}-{unique_suffix}",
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
            "dolrus-app-desktop-gba-path-recovery-repo-{test_name}-{}-{unique_suffix}",
            std::process::id()
        ));

        if temporary_repository_root.exists() {
            fs::remove_dir_all(&temporary_repository_root).unwrap();
        }

        fs::create_dir_all(temporary_repository_root.join("game_library").join("gba")).unwrap();
        fs::create_dir_all(temporary_repository_root.join("captures")).unwrap();

        temporary_repository_root
    }
}
