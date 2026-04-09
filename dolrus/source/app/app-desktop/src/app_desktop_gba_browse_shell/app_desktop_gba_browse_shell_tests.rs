use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use common_errors::DolrusError;

use super::AppDesktopGbaBrowseShellApp;
use super::app_desktop_gba_browse_shell_command_preview::{
    build_active_command_preview_commands_heading, build_active_command_preview_section_heading, build_active_staged_selection_command_preview,
    build_browse_shell_command_lines, build_launch_plan_selection_summary_lines, build_selected_direct_rom_file_command_preview,
    build_selected_repo_command_preview, build_selection_source_summary_lines,
};
use super::app_desktop_gba_browse_shell_launch_execution::{
    AppDesktopGbaBrowseShellLaunchResult, execute_gba_launch_plan_and_load_bitmap_capture_with_executor,
};
use super::app_desktop_gba_browse_shell_persistence::{
    AppDesktopGbaBrowseShellPersistedFailedLaunchRecord, AppDesktopGbaBrowseShellPersistedLaunchRecord, AppDesktopGbaBrowseShellPersistedState,
    save_persisted_browse_shell_state,
};
use super::app_desktop_gba_browse_shell_selection_state::{
    AppDesktopGbaBrowseShellStagedSelectionSource, build_active_staged_selection_rom_file_paths, build_active_staged_selection_summary_line,
    build_active_staged_selection_toolbar_label, build_browse_shell_status_line, build_launch_button_label, build_open_active_staged_selection_button_label,
    build_selected_repo_rom_file_paths, build_selected_repo_rom_queries, build_staged_selection_activity_lines, resolve_active_staged_selection_source,
    retain_existing_direct_rom_file_paths, retain_selected_repo_rom_file_paths_in_catalog, should_show_make_active_button,
};
use crate::{AppDesktopGbaBitmapCapture, AppDesktopGbaBrowseCatalog, AppDesktopGbaBrowseEntry, AppDesktopGbaConsoleLaunchPlan, AppDesktopGbaLaunchPlan};

#[test]
fn build_selected_repo_rom_file_paths_preserve_explicit_staged_order() {
    let selected_repo_rom_file_paths = vec![
        PathBuf::from("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"),
        PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
    ];

    let selected_rom_file_paths = build_selected_repo_rom_file_paths(&selected_repo_rom_file_paths);

    assert_eq!(selected_rom_file_paths, selected_repo_rom_file_paths);
}

#[test]
fn build_selected_repo_rom_queries_preserve_explicit_staged_order() {
    let browse_catalog = build_test_browse_catalog();
    let selected_repo_rom_file_paths = vec![
        PathBuf::from("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"),
        PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
    ];

    let selected_repo_rom_queries = build_selected_repo_rom_queries(&browse_catalog, &selected_repo_rom_file_paths);

    assert_eq!(selected_repo_rom_queries, vec!["Metroid Fusion.gba", "Golden Sun.gba"]);
}

#[test]
fn retain_selected_repo_rom_file_paths_in_catalog_drops_removed_entries_and_preserves_remaining_order() {
    let browse_catalog = AppDesktopGbaBrowseCatalog {
        rom_entries: vec![AppDesktopGbaBrowseEntry {
            cartridge_rom_file_name: "Golden Sun.gba".to_owned(),
            cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
            cartridge_save_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"),
            cartridge_save_file_exists: false,
        }],
    };
    let mut selected_repo_rom_file_paths = vec![
        PathBuf::from("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"),
        PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
    ];

    retain_selected_repo_rom_file_paths_in_catalog(&mut selected_repo_rom_file_paths, &browse_catalog);

    assert_eq!(
        selected_repo_rom_file_paths,
        vec![PathBuf::from(
            "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"
        )]
    );
}

#[test]
fn retain_existing_direct_rom_file_paths_drops_missing_entries() {
    let temporary_repository_root = create_temporary_repository_layout("retain-existing-direct-roms");
    let existing_direct_rom_file_path = temporary_repository_root
        .join("external-roms")
        .join("Golden Sun.gba");
    let missing_direct_rom_file_path = temporary_repository_root
        .join("external-roms")
        .join("Missing.gba");
    let mut selected_direct_rom_file_paths = vec![
        existing_direct_rom_file_path.clone(),
        missing_direct_rom_file_path,
    ];

    fs::create_dir_all(existing_direct_rom_file_path.parent().unwrap()).unwrap();
    fs::write(&existing_direct_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

    retain_existing_direct_rom_file_paths(&mut selected_direct_rom_file_paths);

    assert_eq!(selected_direct_rom_file_paths, vec![existing_direct_rom_file_path]);

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_browse_shell_status_line_prefers_launching_then_error_then_capture_summary() {
    let launch_result = build_test_launch_result();

    assert_eq!(
        build_browse_shell_status_line(true, Some(&launch_result), Some("ignored")),
        "Launching the selected GBA session through app-headless..."
    );
    assert_eq!(
        build_browse_shell_status_line(false, Some(&launch_result), Some("launch failed")),
        "Last error: launch failed"
    );
    assert_eq!(
        build_browse_shell_status_line(false, Some(&launch_result), None),
        "Showing 480 x 320 pixels from 'C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp'."
    );
}

#[test]
fn resolve_active_staged_selection_source_prefers_the_explicit_active_source_when_both_are_staged() {
    assert_eq!(
        resolve_active_staged_selection_source(Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles), true, true),
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles)
    );
}

#[test]
fn resolve_active_staged_selection_source_falls_back_to_the_remaining_staged_source() {
    assert_eq!(
        resolve_active_staged_selection_source(Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection), false, true),
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles)
    );
    assert_eq!(
        resolve_active_staged_selection_source(Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles), true, false),
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection)
    );
}

#[test]
fn build_active_staged_selection_toolbar_label_reports_none_and_each_selection_kind() {
    assert_eq!(build_active_staged_selection_toolbar_label(None), "Active staged: none");
    assert_eq!(
        build_active_staged_selection_toolbar_label(Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection)),
        "Active staged: repo selection"
    );
    assert_eq!(
        build_active_staged_selection_toolbar_label(Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles)),
        "Active staged: picked-file selection"
    );
}

#[test]
fn remove_selected_direct_rom_file_path_drops_only_the_targeted_pick_and_clears_copied_preview_feedback() {
    let mut browse_shell_app = AppDesktopGbaBrowseShellApp::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    browse_shell_app.selected_direct_rom_file_paths = vec![
        PathBuf::from("C:/Projects/Dolrus/external-roms/Golden Sun.gba"),
        PathBuf::from("C:/Projects/Dolrus/external-roms/Metroid Fusion.gba"),
    ];
    browse_shell_app.active_staged_selection_source = Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles);
    browse_shell_app.last_copied_command_label = Some("desktop-picked-files");

    browse_shell_app.remove_selected_direct_rom_file_path(Path::new("C:/Projects/Dolrus/external-roms/Golden Sun.gba"));

    assert_eq!(
        browse_shell_app.selected_direct_rom_file_paths,
        vec![PathBuf::from(
            "C:/Projects/Dolrus/external-roms/Metroid Fusion.gba"
        )]
    );
    assert_eq!(
        browse_shell_app.active_staged_selection_source(),
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles)
    );
    assert_eq!(browse_shell_app.last_copied_command_label, None);
}

#[test]
fn remove_selected_direct_rom_file_path_falls_back_to_repo_selection_when_no_picks_remain() {
    let mut browse_shell_app = AppDesktopGbaBrowseShellApp::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    browse_shell_app.selected_repo_rom_file_paths = vec![PathBuf::from(
        "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba",
    )];
    browse_shell_app.selected_direct_rom_file_paths = vec![PathBuf::from("C:/Projects/Dolrus/external-roms/Golden Sun.gba")];
    browse_shell_app.active_staged_selection_source = Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles);

    browse_shell_app.remove_selected_direct_rom_file_path(Path::new("C:/Projects/Dolrus/external-roms/Golden Sun.gba"));

    assert!(browse_shell_app.selected_direct_rom_file_paths.is_empty());
    assert_eq!(
        browse_shell_app.active_staged_selection_source(),
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection)
    );
}

#[test]
fn add_selected_repo_rom_file_path_appends_new_selection_and_clears_copied_preview_feedback() {
    let mut browse_shell_app = AppDesktopGbaBrowseShellApp::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    browse_shell_app.selected_repo_rom_file_paths = vec![PathBuf::from(
        "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba",
    )];
    browse_shell_app.last_copied_command_label = Some("desktop-selection");

    browse_shell_app.add_selected_repo_rom_file_path(Path::new("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"));

    assert_eq!(
        browse_shell_app.selected_repo_rom_file_paths,
        vec![
            PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
            PathBuf::from("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"),
        ]
    );
    assert_eq!(
        browse_shell_app.active_staged_selection_source(),
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection)
    );
    assert_eq!(browse_shell_app.last_copied_command_label, None);
}

#[test]
fn remove_selected_repo_rom_file_path_drops_only_the_targeted_repo_selection_and_clears_copied_preview_feedback() {
    let mut browse_shell_app = AppDesktopGbaBrowseShellApp::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    browse_shell_app.selected_repo_rom_file_paths = vec![
        PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
        PathBuf::from("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"),
    ];
    browse_shell_app.active_staged_selection_source = Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection);
    browse_shell_app.last_copied_command_label = Some("desktop-selection");

    browse_shell_app.remove_selected_repo_rom_file_path(Path::new("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"));

    assert_eq!(
        browse_shell_app.selected_repo_rom_file_paths,
        vec![PathBuf::from(
            "C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"
        )]
    );
    assert_eq!(
        browse_shell_app.active_staged_selection_source(),
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection)
    );
    assert_eq!(browse_shell_app.last_copied_command_label, None);
}

#[test]
fn move_selected_repo_rom_file_path_reorders_repo_selection_and_clears_copied_preview_feedback() {
    let mut browse_shell_app = AppDesktopGbaBrowseShellApp::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    browse_shell_app.selected_repo_rom_file_paths = vec![
        PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
        PathBuf::from("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"),
    ];
    browse_shell_app.active_staged_selection_source = Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection);
    browse_shell_app.last_copied_command_label = Some("desktop-selection");

    browse_shell_app.move_selected_repo_rom_file_path(1, 0);

    assert_eq!(
        browse_shell_app.selected_repo_rom_file_paths,
        vec![
            PathBuf::from("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"),
            PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
        ]
    );
    assert_eq!(
        browse_shell_app.active_staged_selection_source(),
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection)
    );
    assert_eq!(browse_shell_app.last_copied_command_label, None);
}

#[test]
fn move_selected_repo_rom_file_path_ignores_out_of_bounds_requests() {
    let mut browse_shell_app = AppDesktopGbaBrowseShellApp::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    browse_shell_app.selected_repo_rom_file_paths = vec![
        PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
        PathBuf::from("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"),
    ];
    browse_shell_app.last_copied_command_label = Some("desktop-selection");

    browse_shell_app.move_selected_repo_rom_file_path(0, 3);

    assert_eq!(
        browse_shell_app.selected_repo_rom_file_paths,
        vec![
            PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
            PathBuf::from("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"),
        ]
    );
    assert_eq!(browse_shell_app.last_copied_command_label, Some("desktop-selection"));
}

#[test]
fn move_selected_direct_rom_file_path_reorders_picks_and_clears_copied_preview_feedback() {
    let mut browse_shell_app = AppDesktopGbaBrowseShellApp::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    browse_shell_app.selected_direct_rom_file_paths = vec![
        PathBuf::from("C:/Projects/Dolrus/external-roms/Golden Sun.gba"),
        PathBuf::from("C:/Projects/Dolrus/external-roms/Metroid Fusion.gba"),
        PathBuf::from("C:/Projects/Dolrus/external-roms/Mario & Luigi.gba"),
    ];
    browse_shell_app.active_staged_selection_source = Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles);
    browse_shell_app.last_copied_command_label = Some("desktop-picked-files");

    browse_shell_app.move_selected_direct_rom_file_path(2, 1);

    assert_eq!(
        browse_shell_app.selected_direct_rom_file_paths,
        vec![
            PathBuf::from("C:/Projects/Dolrus/external-roms/Golden Sun.gba"),
            PathBuf::from("C:/Projects/Dolrus/external-roms/Mario & Luigi.gba"),
            PathBuf::from("C:/Projects/Dolrus/external-roms/Metroid Fusion.gba"),
        ]
    );
    assert_eq!(
        browse_shell_app.active_staged_selection_source(),
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles)
    );
    assert_eq!(browse_shell_app.last_copied_command_label, None);
}

#[test]
fn move_selected_direct_rom_file_path_ignores_out_of_bounds_requests() {
    let mut browse_shell_app = AppDesktopGbaBrowseShellApp::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    browse_shell_app.selected_direct_rom_file_paths = vec![
        PathBuf::from("C:/Projects/Dolrus/external-roms/Golden Sun.gba"),
        PathBuf::from("C:/Projects/Dolrus/external-roms/Metroid Fusion.gba"),
    ];
    browse_shell_app.last_copied_command_label = Some("desktop-picked-files");

    browse_shell_app.move_selected_direct_rom_file_path(1, 3);

    assert_eq!(
        browse_shell_app.selected_direct_rom_file_paths,
        vec![
            PathBuf::from("C:/Projects/Dolrus/external-roms/Golden Sun.gba"),
            PathBuf::from("C:/Projects/Dolrus/external-roms/Metroid Fusion.gba"),
        ]
    );
    assert_eq!(browse_shell_app.last_copied_command_label, Some("desktop-picked-files"));
}

#[test]
fn app_new_restores_persisted_state_and_drops_stale_repo_and_direct_entries() {
    let temporary_repository_root = create_temporary_repository_layout("restore-persisted-state");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
    let existing_repo_rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
    let stale_repo_rom_file_path = gba_game_library_directory.join("Missing.gba");
    let external_rom_directory = temporary_repository_root.join("external-roms");
    let existing_direct_rom_file_path = external_rom_directory.join("Metroid Fusion.gba");
    let stale_direct_rom_file_path = external_rom_directory.join("Missing.gba");
    let state_file_path = temporary_repository_root
        .join("dolrus")
        .join("target")
        .join("app-desktop-gba-browse-shell-state.json");
    let browse_catalog = AppDesktopGbaBrowseCatalog {
        rom_entries: vec![AppDesktopGbaBrowseEntry {
            cartridge_rom_file_name: "Golden Sun.gba".to_owned(),
            cartridge_rom_file_path: existing_repo_rom_file_path.clone(),
            cartridge_save_file_path: existing_repo_rom_file_path.with_extension("sav"),
            cartridge_save_file_exists: false,
        }],
    };

    fs::write(&existing_repo_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    fs::create_dir_all(&external_rom_directory).unwrap();
    fs::write(&existing_direct_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    save_persisted_browse_shell_state(
        &state_file_path,
        &AppDesktopGbaBrowseShellPersistedState {
            selected_repo_rom_file_paths: vec![stale_repo_rom_file_path, existing_repo_rom_file_path.clone()],
            selected_direct_rom_file_paths: vec![
                stale_direct_rom_file_path,
                existing_direct_rom_file_path.clone(),
            ],
            active_staged_selection_source: Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles),
            last_incomplete_launch_plan: None,
            last_successful_launch_record: None,
            last_failed_launch_record: None,
        },
    )
    .unwrap();

    let browse_shell_app = AppDesktopGbaBrowseShellApp::new(nested_working_directory, browse_catalog);

    assert_eq!(browse_shell_app.selected_repo_rom_file_paths, vec![existing_repo_rom_file_path]);
    assert_eq!(browse_shell_app.selected_direct_rom_file_paths, vec![existing_direct_rom_file_path]);
    assert_eq!(
        browse_shell_app.active_staged_selection_source(),
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles)
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_persisted_state_includes_the_last_incomplete_launch_plan() {
    let mut browse_shell_app = AppDesktopGbaBrowseShellApp::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    let last_incomplete_launch_plan = build_test_launch_plan();
    browse_shell_app.last_attempted_launch_plan = Some(last_incomplete_launch_plan.clone());
    browse_shell_app.last_incomplete_launch_plan = Some(last_incomplete_launch_plan.clone());

    let persisted_state = browse_shell_app.build_persisted_state();

    assert_eq!(persisted_state.last_incomplete_launch_plan, Some(last_incomplete_launch_plan));
}

#[test]
fn build_persisted_state_includes_the_last_successful_launch_record() {
    let mut browse_shell_app = AppDesktopGbaBrowseShellApp::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    let last_launch_result = build_test_launch_result();
    browse_shell_app.last_launch_result = Some(last_launch_result.clone());

    let persisted_state = browse_shell_app.build_persisted_state();

    assert_eq!(
        persisted_state.last_successful_launch_record,
        Some(AppDesktopGbaBrowseShellPersistedLaunchRecord {
            launch_plan: last_launch_result.launch_plan,
            headless_output: last_launch_result.headless_output,
        })
    );
}

#[test]
fn build_persisted_state_includes_the_last_failed_launch_record() {
    let mut browse_shell_app = AppDesktopGbaBrowseShellApp::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    let last_attempted_launch_plan = build_test_launch_plan();
    browse_shell_app.last_attempted_launch_plan = Some(last_attempted_launch_plan.clone());
    browse_shell_app.last_failed_launch_record = Some(AppDesktopGbaBrowseShellPersistedFailedLaunchRecord {
        launch_plan: last_attempted_launch_plan.clone(),
        error_message: "headless bridge failed".to_owned(),
    });
    browse_shell_app.last_error_message = Some("headless bridge failed".to_owned());

    let persisted_state = browse_shell_app.build_persisted_state();

    assert_eq!(
        persisted_state.last_failed_launch_record,
        Some(AppDesktopGbaBrowseShellPersistedFailedLaunchRecord {
            launch_plan: last_attempted_launch_plan,
            error_message: "headless bridge failed".to_owned(),
        })
    );
}

#[test]
fn app_new_restores_the_last_successful_launch_result_from_persisted_state() {
    let temporary_repository_root = create_temporary_repository_layout("restore-last-launch-result");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
    let rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
    let bitmap_file_path = temporary_repository_root
        .join("captures")
        .join("app-desktop-gba-session.bmp");
    let expected_launch_plan = AppDesktopGbaLaunchPlan {
        console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
            console_index: 0,
            bios_file_path: temporary_repository_root
                .join("game_library")
                .join("gba_bios.bin"),
            cartridge_rom_file_path: rom_file_path.clone(),
            cartridge_save_output_file_path: gba_game_library_directory.join("Golden Sun.sav"),
        }],
        bitmap_output_file_path: bitmap_file_path.clone(),
    };
    let state_file_path = temporary_repository_root
        .join("dolrus")
        .join("target")
        .join("app-desktop-gba-browse-shell-state.json");
    let browse_catalog = AppDesktopGbaBrowseCatalog {
        rom_entries: vec![AppDesktopGbaBrowseEntry {
            cartridge_rom_file_name: "Golden Sun.gba".to_owned(),
            cartridge_rom_file_path: rom_file_path.clone(),
            cartridge_save_file_path: rom_file_path.with_extension("sav"),
            cartridge_save_file_exists: false,
        }],
    };

    fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    fs::create_dir_all(bitmap_file_path.parent().unwrap()).unwrap();
    fs::write(
        &bitmap_file_path,
        build_test_bitmap_bytes(2, 1, true, &[[0x01, 0x02, 0x03, 0xFF], [0x04, 0x05, 0x06, 0xFF]]),
    )
    .unwrap();
    save_persisted_browse_shell_state(
        &state_file_path,
        &AppDesktopGbaBrowseShellPersistedState {
            selected_repo_rom_file_paths: vec![rom_file_path.clone()],
            selected_direct_rom_file_paths: Vec::new(),
            active_staged_selection_source: Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection),
            last_incomplete_launch_plan: None,
            last_successful_launch_record: Some(AppDesktopGbaBrowseShellPersistedLaunchRecord {
                launch_plan: expected_launch_plan.clone(),
                headless_output: "Published frames: 1.".to_owned(),
            }),
            last_failed_launch_record: None,
        },
    )
    .unwrap();

    let browse_shell_app = AppDesktopGbaBrowseShellApp::new(nested_working_directory, browse_catalog);
    let restored_launch_result = browse_shell_app.last_launch_result.as_ref().unwrap();

    assert_eq!(browse_shell_app.last_attempted_launch_plan, Some(expected_launch_plan));
    assert_eq!(restored_launch_result.headless_output, "Published frames: 1.");
    assert_eq!(restored_launch_result.bitmap_capture.file_path(), bitmap_file_path.as_path());
    assert_eq!(restored_launch_result.bitmap_capture.width(), 2);
    assert_eq!(restored_launch_result.bitmap_capture.height(), 1);
    assert_eq!(browse_shell_app.last_error_message, None);

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn app_new_restores_the_last_failed_launch_attempt_from_persisted_state() {
    let temporary_repository_root = create_temporary_repository_layout("restore-last-failed-launch");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
    let rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
    let expected_launch_plan = AppDesktopGbaLaunchPlan {
        console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
            console_index: 0,
            bios_file_path: temporary_repository_root
                .join("game_library")
                .join("gba_bios.bin"),
            cartridge_rom_file_path: rom_file_path.clone(),
            cartridge_save_output_file_path: gba_game_library_directory.join("Golden Sun.sav"),
        }],
        bitmap_output_file_path: temporary_repository_root
            .join("captures")
            .join("missing-app-desktop-gba-session.bmp"),
    };
    let state_file_path = temporary_repository_root
        .join("dolrus")
        .join("target")
        .join("app-desktop-gba-browse-shell-state.json");
    let browse_catalog = AppDesktopGbaBrowseCatalog {
        rom_entries: vec![AppDesktopGbaBrowseEntry {
            cartridge_rom_file_name: "Golden Sun.gba".to_owned(),
            cartridge_rom_file_path: rom_file_path.clone(),
            cartridge_save_file_path: rom_file_path.with_extension("sav"),
            cartridge_save_file_exists: false,
        }],
    };

    fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    save_persisted_browse_shell_state(
        &state_file_path,
        &AppDesktopGbaBrowseShellPersistedState {
            selected_repo_rom_file_paths: vec![rom_file_path.clone()],
            selected_direct_rom_file_paths: Vec::new(),
            active_staged_selection_source: Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection),
            last_incomplete_launch_plan: None,
            last_successful_launch_record: None,
            last_failed_launch_record: Some(AppDesktopGbaBrowseShellPersistedFailedLaunchRecord {
                launch_plan: expected_launch_plan.clone(),
                error_message: "headless bridge failed".to_owned(),
            }),
        },
    )
    .unwrap();

    let browse_shell_app = AppDesktopGbaBrowseShellApp::new(nested_working_directory, browse_catalog);

    assert_eq!(browse_shell_app.last_attempted_launch_plan, Some(expected_launch_plan.clone()));
    assert_eq!(browse_shell_app.last_launch_result, None);
    assert_eq!(browse_shell_app.last_error_message, Some("headless bridge failed".to_owned()));
    assert_eq!(
        browse_shell_app.last_failed_launch_record,
        Some(AppDesktopGbaBrowseShellPersistedFailedLaunchRecord {
            launch_plan: expected_launch_plan,
            error_message: "headless bridge failed".to_owned(),
        })
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn app_new_restores_an_incomplete_launch_attempt_without_dropping_the_last_successful_capture() {
    let temporary_repository_root = create_temporary_repository_layout("restore-incomplete-over-success");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
    let rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
    let successful_bitmap_file_path = temporary_repository_root
        .join("captures")
        .join("app-desktop-gba-session.bmp");
    let successful_launch_plan = AppDesktopGbaLaunchPlan {
        console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
            console_index: 0,
            bios_file_path: temporary_repository_root
                .join("game_library")
                .join("gba_bios.bin"),
            cartridge_rom_file_path: rom_file_path.clone(),
            cartridge_save_output_file_path: gba_game_library_directory.join("Golden Sun.sav"),
        }],
        bitmap_output_file_path: successful_bitmap_file_path.clone(),
    };
    let incomplete_launch_plan = AppDesktopGbaLaunchPlan {
        console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
            console_index: 0,
            bios_file_path: temporary_repository_root
                .join("game_library")
                .join("gba_bios.bin"),
            cartridge_rom_file_path: rom_file_path.clone(),
            cartridge_save_output_file_path: gba_game_library_directory.join("Golden Sun.sav"),
        }],
        bitmap_output_file_path: temporary_repository_root
            .join("captures")
            .join("incomplete-app-desktop-gba-session.bmp"),
    };
    let state_file_path = temporary_repository_root
        .join("dolrus")
        .join("target")
        .join("app-desktop-gba-browse-shell-state.json");
    let browse_catalog = AppDesktopGbaBrowseCatalog {
        rom_entries: vec![AppDesktopGbaBrowseEntry {
            cartridge_rom_file_name: "Golden Sun.gba".to_owned(),
            cartridge_rom_file_path: rom_file_path.clone(),
            cartridge_save_file_path: rom_file_path.with_extension("sav"),
            cartridge_save_file_exists: false,
        }],
    };

    fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    fs::create_dir_all(successful_bitmap_file_path.parent().unwrap()).unwrap();
    fs::write(
        &successful_bitmap_file_path,
        build_test_bitmap_bytes(2, 1, true, &[[0x01, 0x02, 0x03, 0xFF], [0x04, 0x05, 0x06, 0xFF]]),
    )
    .unwrap();
    save_persisted_browse_shell_state(
        &state_file_path,
        &AppDesktopGbaBrowseShellPersistedState {
            selected_repo_rom_file_paths: vec![rom_file_path.clone()],
            selected_direct_rom_file_paths: Vec::new(),
            active_staged_selection_source: Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection),
            last_incomplete_launch_plan: Some(incomplete_launch_plan.clone()),
            last_successful_launch_record: Some(AppDesktopGbaBrowseShellPersistedLaunchRecord {
                launch_plan: successful_launch_plan.clone(),
                headless_output: "Published frames: 1.".to_owned(),
            }),
            last_failed_launch_record: None,
        },
    )
    .unwrap();

    let browse_shell_app = AppDesktopGbaBrowseShellApp::new(nested_working_directory, browse_catalog);
    let restored_launch_result = browse_shell_app.last_launch_result.as_ref().unwrap();

    assert_eq!(browse_shell_app.last_attempted_launch_plan, Some(incomplete_launch_plan.clone()));
    assert_eq!(browse_shell_app.last_incomplete_launch_plan, Some(incomplete_launch_plan));
    assert_eq!(
        browse_shell_app.last_error_message,
        Some("The last GBA launch did not finish before the native browse shell closed. Retry the launch to continue.".to_owned())
    );
    assert_eq!(restored_launch_result.launch_plan, successful_launch_plan);
    assert_eq!(restored_launch_result.bitmap_capture.file_path(), successful_bitmap_file_path.as_path());
    assert_eq!(browse_shell_app.last_failed_launch_record, None);

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn app_new_restores_failed_retry_context_without_dropping_the_last_successful_capture() {
    let temporary_repository_root = create_temporary_repository_layout("restore-failed-over-success");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
    let rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
    let successful_bitmap_file_path = temporary_repository_root
        .join("captures")
        .join("app-desktop-gba-session.bmp");
    let successful_launch_plan = AppDesktopGbaLaunchPlan {
        console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
            console_index: 0,
            bios_file_path: temporary_repository_root
                .join("game_library")
                .join("gba_bios.bin"),
            cartridge_rom_file_path: rom_file_path.clone(),
            cartridge_save_output_file_path: gba_game_library_directory.join("Golden Sun.sav"),
        }],
        bitmap_output_file_path: successful_bitmap_file_path.clone(),
    };
    let failed_launch_plan = AppDesktopGbaLaunchPlan {
        console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
            console_index: 0,
            bios_file_path: temporary_repository_root
                .join("game_library")
                .join("gba_bios.bin"),
            cartridge_rom_file_path: rom_file_path.clone(),
            cartridge_save_output_file_path: gba_game_library_directory.join("Golden Sun.sav"),
        }],
        bitmap_output_file_path: temporary_repository_root
            .join("captures")
            .join("missing-app-desktop-gba-session.bmp"),
    };
    let state_file_path = temporary_repository_root
        .join("dolrus")
        .join("target")
        .join("app-desktop-gba-browse-shell-state.json");
    let browse_catalog = AppDesktopGbaBrowseCatalog {
        rom_entries: vec![AppDesktopGbaBrowseEntry {
            cartridge_rom_file_name: "Golden Sun.gba".to_owned(),
            cartridge_rom_file_path: rom_file_path.clone(),
            cartridge_save_file_path: rom_file_path.with_extension("sav"),
            cartridge_save_file_exists: false,
        }],
    };

    fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    fs::create_dir_all(successful_bitmap_file_path.parent().unwrap()).unwrap();
    fs::write(
        &successful_bitmap_file_path,
        build_test_bitmap_bytes(2, 1, true, &[[0x01, 0x02, 0x03, 0xFF], [0x04, 0x05, 0x06, 0xFF]]),
    )
    .unwrap();
    save_persisted_browse_shell_state(
        &state_file_path,
        &AppDesktopGbaBrowseShellPersistedState {
            selected_repo_rom_file_paths: vec![rom_file_path.clone()],
            selected_direct_rom_file_paths: Vec::new(),
            active_staged_selection_source: Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection),
            last_incomplete_launch_plan: None,
            last_successful_launch_record: Some(AppDesktopGbaBrowseShellPersistedLaunchRecord {
                launch_plan: successful_launch_plan.clone(),
                headless_output: "Published frames: 1.".to_owned(),
            }),
            last_failed_launch_record: Some(AppDesktopGbaBrowseShellPersistedFailedLaunchRecord {
                launch_plan: failed_launch_plan.clone(),
                error_message: "latest retry failed".to_owned(),
            }),
        },
    )
    .unwrap();

    let browse_shell_app = AppDesktopGbaBrowseShellApp::new(nested_working_directory, browse_catalog);
    let restored_launch_result = browse_shell_app.last_launch_result.as_ref().unwrap();

    assert_eq!(browse_shell_app.last_attempted_launch_plan, Some(failed_launch_plan.clone()));
    assert_eq!(browse_shell_app.last_error_message, Some("latest retry failed".to_owned()));
    assert_eq!(restored_launch_result.launch_plan, successful_launch_plan);
    assert_eq!(restored_launch_result.bitmap_capture.file_path(), successful_bitmap_file_path.as_path());
    assert_eq!(
        browse_shell_app.last_failed_launch_record,
        Some(AppDesktopGbaBrowseShellPersistedFailedLaunchRecord {
            launch_plan: failed_launch_plan,
            error_message: "latest retry failed".to_owned(),
        })
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_launch_button_label_marks_only_the_active_staged_source() {
    assert_eq!(
        build_launch_button_label(
            AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection,
            Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection),
        ),
        "Open Selected (Active)"
    );
    assert_eq!(
        build_launch_button_label(
            AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection,
            Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles),
        ),
        "Open Selected"
    );
    assert_eq!(
        build_launch_button_label(
            AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles,
            Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles),
        ),
        "Open Picked Files (Active)"
    );
}

#[test]
fn build_open_active_staged_selection_button_label_matches_the_active_source() {
    assert_eq!(
        build_open_active_staged_selection_button_label(Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection)),
        "Open Active Repo Selection"
    );
    assert_eq!(
        build_open_active_staged_selection_button_label(Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles)),
        "Open Active Picked Files"
    );
    assert_eq!(build_open_active_staged_selection_button_label(None), "Open Active Selection");
}

#[test]
fn should_show_make_active_button_only_when_both_sources_are_staged_and_this_source_is_inactive() {
    assert!(should_show_make_active_button(
        AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection,
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles),
        true,
        true,
    ));
    assert!(!should_show_make_active_button(
        AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles,
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles),
        true,
        true,
    ));
    assert!(!should_show_make_active_button(
        AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection,
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles),
        true,
        false,
    ));
}

#[test]
fn build_active_staged_selection_summary_line_reports_the_current_active_target() {
    assert_eq!(
        build_active_staged_selection_summary_line(Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection), 2, 1),
        "Active launch target: repo selection in its current console order (2 GBA consoles)."
    );
    assert_eq!(
        build_active_staged_selection_summary_line(Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles), 1, 3),
        "Active launch target: picked-file selection in its current console order (3 GBA consoles)."
    );
    assert_eq!(
        build_active_staged_selection_summary_line(None, 0, 0),
        "Stage repo ROMs or picked files to enable one-click active launch."
    );
}

#[test]
fn build_staged_selection_activity_lines_focus_on_the_active_source_only() {
    assert_eq!(
        build_staged_selection_activity_lines(Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles), 1, 2),
        vec![
            "Active staged source: picked-file selection (2 GBA consoles).".to_owned(),
            "Use 'Open Picked Files (Active)' to launch the active picked-file selection.".to_owned(),
        ]
    );
    assert_eq!(
        build_staged_selection_activity_lines(None, 0, 0),
        vec![
            "No GBA selection is currently staged for launch.".to_owned(),
            "Select repo ROMs or pick ROM files to prepare a launch.".to_owned(),
        ]
    );
}

#[test]
fn build_active_staged_selection_rom_file_paths_returns_only_the_active_selection_paths() {
    let selected_repo_rom_file_paths = vec![
        PathBuf::from("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"),
        PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
    ];
    let selected_direct_rom_file_paths = vec![
        PathBuf::from("C:/Projects/Dolrus/external-roms/Mario & Luigi.gba"),
        PathBuf::from("C:/Projects/Dolrus/external-roms/Golden Sun.gba"),
    ];

    assert_eq!(
        build_active_staged_selection_rom_file_paths(
            Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection),
            &selected_repo_rom_file_paths,
            &selected_direct_rom_file_paths,
        ),
        Some(selected_repo_rom_file_paths.clone())
    );
    assert_eq!(
        build_active_staged_selection_rom_file_paths(
            Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles),
            &selected_repo_rom_file_paths,
            &selected_direct_rom_file_paths,
        ),
        Some(selected_direct_rom_file_paths)
    );
    assert_eq!(build_active_staged_selection_rom_file_paths(None, &selected_repo_rom_file_paths, &[]), None);
}

#[test]
fn active_command_preview_headings_match_the_active_source_only() {
    assert_eq!(
        build_active_command_preview_section_heading(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection),
        "Active repo selection."
    );
    assert_eq!(
        build_active_command_preview_commands_heading(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles),
        "Copy-ready commands for the active picked-file selection."
    );
}

#[test]
fn build_active_staged_selection_command_preview_returns_only_the_active_source_preview() {
    let browse_catalog = build_test_browse_catalog();
    let selected_repo_rom_file_paths = vec![PathBuf::from(
        "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba",
    )];
    let selected_direct_rom_file_paths = vec![PathBuf::from("C:/Projects/Dolrus/external-roms/Golden Sun.gba")];
    let active_command_preview = build_active_staged_selection_command_preview(
        Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles),
        Path::new("C:/Projects/Dolrus/dolrus"),
        &browse_catalog,
        &selected_repo_rom_file_paths,
        &selected_direct_rom_file_paths,
    )
    .unwrap();

    assert_eq!(
        active_command_preview.selection_summary_lines[0],
        "Current picked-file selection spans 1 GBA console."
    );
    assert!(active_command_preview.selection_summary_lines[1].contains("C:/Projects/Dolrus/external-roms/Golden Sun.gba"));
    assert_eq!(active_command_preview.command_lines.len(), 2);
    assert_eq!(active_command_preview.command_lines[0].label, "desktop-picked-files");
    assert_eq!(active_command_preview.command_lines[1].label, "headless-picked-files");
}

#[test]
fn build_selected_repo_command_preview_returns_desktop_and_headless_commands_for_the_current_selection() {
    let temporary_repository_root = create_temporary_repository_layout("selection-command-preview");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
    let first_rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
    let second_rom_file_path = gba_game_library_directory.join("Metroid Fusion.gba");

    fs::write(&first_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    fs::write(&second_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

    let browse_catalog = build_test_browse_catalog_from_paths(&first_rom_file_path, &second_rom_file_path);
    let selected_repo_rom_file_paths = vec![second_rom_file_path.clone(), first_rom_file_path.clone()];

    let command_preview = build_selected_repo_command_preview(&nested_working_directory, &browse_catalog, &selected_repo_rom_file_paths);

    assert_eq!(
        command_preview.selection_summary_lines,
        vec![
            "Current repo selection spans 2 GBA consoles.".to_owned(),
            format!(
                "Console 0: {} -> {}",
                second_rom_file_path.display(),
                second_rom_file_path.with_extension("sav").display()
            ),
            format!(
                "Console 1: {} -> {}",
                first_rom_file_path.display(),
                first_rom_file_path.with_extension("sav").display()
            ),
            format!(
                "Bitmap output: {}",
                temporary_repository_root
                    .join("captures")
                    .join("app-desktop-gba-session.bmp")
                    .display()
            ),
        ]
    );
    assert_eq!(command_preview.command_lines.len(), 2);
    assert_eq!(command_preview.command_lines[0].label, "desktop-selection");
    assert_eq!(
        command_preview.command_lines[0].command_line,
        "cargo run -q -p app-desktop -- --open-game-library-gba-rom \"Metroid Fusion.gba\" --open-game-library-gba-rom \"Golden Sun.gba\""
    );
    assert_eq!(command_preview.command_lines[1].label, "headless-selection");
    assert!(
        command_preview.command_lines[1]
            .command_line
            .contains("cargo run -q -p app-headless -- gba-linked-run --gba-count 2")
    );
    assert!(command_preview.preview_message.is_none());

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_selected_repo_command_preview_reports_headless_preview_failures_without_hiding_the_desktop_command() {
    let browse_catalog = build_test_browse_catalog();
    let selected_repo_rom_file_paths = vec![PathBuf::from(
        "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba",
    )];
    let isolated_working_directory = std::env::temp_dir().join("dolrus-app-desktop-selection-preview-missing-root");

    let command_preview = build_selected_repo_command_preview(&isolated_working_directory, &browse_catalog, &selected_repo_rom_file_paths);

    assert_eq!(
        command_preview.selection_summary_lines,
        vec![
            "Current repo selection spans 1 GBA console.".to_owned(),
            "Console 0 source: Golden Sun.gba".to_owned(),
        ]
    );
    assert_eq!(command_preview.command_lines.len(), 1);
    assert_eq!(command_preview.command_lines[0].label, "desktop-selection");
    assert_eq!(
        command_preview.command_lines[0].command_line,
        "cargo run -q -p app-desktop -- --open-game-library-gba-rom \"Golden Sun.gba\""
    );
    assert_eq!(
        command_preview.preview_message,
        Some(format!(
            "Current selection headless preview unavailable: app-headless could not find the repo root while resolving --open-gba-rom-file from '{}'",
            isolated_working_directory.display()
        ))
    );
}

#[test]
fn build_selected_direct_rom_file_command_preview_returns_desktop_and_headless_commands_for_picked_files() {
    let temporary_repository_root = create_temporary_repository_layout("direct-command-preview");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let external_rom_directory = temporary_repository_root.join("external-roms");
    let first_rom_file_path = external_rom_directory.join("Golden Sun.gba");
    let second_rom_file_path = external_rom_directory.join("Mario & Luigi.gba");

    fs::create_dir_all(&external_rom_directory).unwrap();
    fs::write(&first_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    fs::write(&second_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

    let command_preview =
        build_selected_direct_rom_file_command_preview(&nested_working_directory, &[first_rom_file_path.clone(), second_rom_file_path.clone()]);

    assert_eq!(
        command_preview.selection_summary_lines,
        vec![
            "Current picked-file selection spans 2 GBA consoles.".to_owned(),
            format!(
                "Console 0: {} -> {}",
                first_rom_file_path.display(),
                first_rom_file_path.with_extension("sav").display()
            ),
            format!(
                "Console 1: {} -> {}",
                second_rom_file_path.display(),
                second_rom_file_path.with_extension("sav").display()
            ),
            format!(
                "Bitmap output: {}",
                temporary_repository_root
                    .join("captures")
                    .join("app-desktop-gba-session.bmp")
                    .display()
            ),
        ]
    );
    assert_eq!(command_preview.command_lines.len(), 2);
    assert_eq!(command_preview.command_lines[0].label, "desktop-picked-files");
    assert_eq!(
        command_preview.command_lines[0].command_line,
        format!(
            "cargo run -q -p app-desktop -- --open-gba-rom-file \"{}\" --open-gba-rom-file \"{}\"",
            first_rom_file_path.display(),
            second_rom_file_path.display()
        )
    );
    assert_eq!(command_preview.command_lines[1].label, "headless-picked-files");
    assert!(
        command_preview.command_lines[1]
            .command_line
            .contains("cargo run -q -p app-headless -- gba-linked-run --gba-count 2")
    );
    assert!(command_preview.preview_message.is_none());

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_selected_direct_rom_file_command_preview_reports_headless_preview_failures_without_hiding_the_desktop_command() {
    let selected_direct_rom_file_paths = vec![PathBuf::from("C:/Projects/Dolrus/external-roms/Golden Sun.gba")];
    let isolated_working_directory = std::env::temp_dir().join("dolrus-app-desktop-direct-preview-missing-root");

    let command_preview = build_selected_direct_rom_file_command_preview(&isolated_working_directory, &selected_direct_rom_file_paths);

    assert_eq!(
        command_preview.selection_summary_lines,
        vec![
            "Current picked-file selection spans 1 GBA console.".to_owned(),
            "Console 0 source: C:/Projects/Dolrus/external-roms/Golden Sun.gba".to_owned(),
        ]
    );
    assert_eq!(command_preview.command_lines.len(), 1);
    assert_eq!(command_preview.command_lines[0].label, "desktop-picked-files");
    assert_eq!(
        command_preview.command_lines[0].command_line,
        "cargo run -q -p app-desktop -- --open-gba-rom-file \"C:/Projects/Dolrus/external-roms/Golden Sun.gba\""
    );
    assert_eq!(
        command_preview.preview_message,
        Some(format!(
            "Current picked-file headless preview unavailable: app-headless could not find the repo root while resolving --open-gba-rom-file from '{}'",
            isolated_working_directory.display()
        ))
    );
}

#[test]
fn build_browse_shell_command_lines_return_retry_and_headless_commands_for_the_last_attempt() {
    let command_lines = build_browse_shell_command_lines(Some(&build_test_launch_plan()));

    assert_eq!(command_lines.len(), 2);
    assert_eq!(command_lines[0].label, "desktop-retry");
    assert!(command_lines[0].command_line.contains("--open-gba-rom-file"));
    assert!(command_lines[0].command_line.contains("--render-bitmap-file"));
    assert_eq!(command_lines[1].label, "headless-launch");
    assert!(
        command_lines[1]
            .command_line
            .contains("cargo run -q -p app-headless -- gba-linked-run")
    );
}

#[test]
fn build_browse_shell_command_lines_return_no_commands_without_a_launch_attempt() {
    assert!(build_browse_shell_command_lines(None).is_empty());
}

#[test]
fn build_selection_source_summary_lines_use_console_ordered_source_entries() {
    let selection_summary_lines =
        build_selection_source_summary_lines("Current repo selection", &["Golden Sun.gba".to_owned(), "Metroid Fusion.gba".to_owned()]);

    assert_eq!(
        selection_summary_lines,
        vec![
            "Current repo selection spans 2 GBA consoles.".to_owned(),
            "Console 0 source: Golden Sun.gba".to_owned(),
            "Console 1 source: Metroid Fusion.gba".to_owned(),
        ]
    );
}

#[test]
fn build_launch_plan_selection_summary_lines_include_save_and_bitmap_outputs() {
    let selection_summary_lines = build_launch_plan_selection_summary_lines("Current picked-file selection", &build_test_launch_plan());

    assert_eq!(
        selection_summary_lines,
        vec![
            "Current picked-file selection spans 2 GBA consoles.".to_owned(),
            "Console 0: C:/Projects/Dolrus/game_library/gba/Golden Sun.gba -> C:/Projects/Dolrus/game_library/gba/Golden Sun.sav".to_owned(),
            "Console 1: C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba -> C:/Projects/Dolrus/game_library/gba/Metroid Fusion.sav".to_owned(),
            "Bitmap output: C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp".to_owned(),
        ]
    );
}

#[test]
fn execute_gba_launch_plan_and_load_bitmap_capture_runs_the_headless_bridge_before_loading_the_bitmap_capture() {
    let launch_plan = build_test_launch_plan();
    let launch_result = execute_gba_launch_plan_and_load_bitmap_capture_with_executor(
        Path::new("C:/Projects/Dolrus/dolrus"),
        launch_plan.clone(),
        |working_directory, received_launch_plan| {
            assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
            assert_eq!(received_launch_plan, &launch_plan);
            Ok("Published frames: 2.".to_owned())
        },
        |bitmap_file_path| {
            assert_eq!(bitmap_file_path, Path::new("C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp"));
            Ok(AppDesktopGbaBitmapCapture::new_for_tests(
                bitmap_file_path.to_path_buf(),
                480,
                320,
                vec![0u8; 480 * 320 * 4],
            ))
        },
    )
    .unwrap();

    assert_eq!(launch_result.launch_plan, launch_plan);
    assert_eq!(launch_result.headless_output, "Published frames: 2.");
    assert_eq!(launch_result.bitmap_capture.width(), 480);
    assert_eq!(launch_result.bitmap_capture.height(), 320);
}

#[test]
fn execute_gba_launch_plan_and_load_bitmap_capture_propagates_bitmap_load_failures() {
    let error = execute_gba_launch_plan_and_load_bitmap_capture_with_executor(
        Path::new("C:/Projects/Dolrus/dolrus"),
        build_test_launch_plan(),
        |_working_directory, _received_launch_plan| Ok("Published frames: 1.".to_owned()),
        |_bitmap_file_path| Err(DolrusError::new("bitmap load failed")),
    )
    .unwrap_err();

    assert_eq!(error.message(), "bitmap load failed");
}

fn build_test_browse_catalog() -> AppDesktopGbaBrowseCatalog {
    build_test_browse_catalog_from_paths(
        Path::new("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
        Path::new("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"),
    )
}

fn build_test_browse_catalog_from_paths(
    first_rom_file_path: &Path,
    second_rom_file_path: &Path,
) -> AppDesktopGbaBrowseCatalog {
    AppDesktopGbaBrowseCatalog {
        rom_entries: vec![
            AppDesktopGbaBrowseEntry {
                cartridge_rom_file_name: "Golden Sun.gba".to_owned(),
                cartridge_rom_file_path: first_rom_file_path.to_path_buf(),
                cartridge_save_file_path: first_rom_file_path.with_extension("sav"),
                cartridge_save_file_exists: false,
            },
            AppDesktopGbaBrowseEntry {
                cartridge_rom_file_name: "Metroid Fusion.gba".to_owned(),
                cartridge_rom_file_path: second_rom_file_path.to_path_buf(),
                cartridge_save_file_path: second_rom_file_path.with_extension("sav"),
                cartridge_save_file_exists: true,
            },
        ],
    }
}

fn build_test_launch_plan() -> AppDesktopGbaLaunchPlan {
    AppDesktopGbaLaunchPlan {
        console_launch_plans: vec![
            AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: "C:/Projects/Dolrus/game_library/gba_bios.bin".into(),
                cartridge_rom_file_path: "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba".into(),
                cartridge_save_output_file_path: "C:/Projects/Dolrus/game_library/gba/Golden Sun.sav".into(),
            },
            AppDesktopGbaConsoleLaunchPlan {
                console_index: 1,
                bios_file_path: "C:/Projects/Dolrus/game_library/gba_bios.bin".into(),
                cartridge_rom_file_path: "C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba".into(),
                cartridge_save_output_file_path: "C:/Projects/Dolrus/game_library/gba/Metroid Fusion.sav".into(),
            },
        ],
        bitmap_output_file_path: "C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp".into(),
    }
}

fn build_test_launch_result() -> AppDesktopGbaBrowseShellLaunchResult {
    AppDesktopGbaBrowseShellLaunchResult {
        launch_plan: build_test_launch_plan(),
        headless_output: "Published frames: 2.".to_owned(),
        bitmap_capture: AppDesktopGbaBitmapCapture::new_for_tests(
            "C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp".into(),
            480,
            320,
            vec![0u8; 480 * 320 * 4],
        ),
    }
}

fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
    let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let temporary_repository_root = std::env::temp_dir().join(format!("dolrus-app-desktop-{test_name}-{}-{unique_suffix}", std::process::id()));

    if temporary_repository_root.exists() {
        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    fs::create_dir_all(temporary_repository_root.join("game_library").join("gba")).unwrap();
    fs::create_dir_all(temporary_repository_root.join("dolrus").join("source")).unwrap();
    fs::write(temporary_repository_root.join("AGENTS.md"), "# test").unwrap();
    fs::write(
        temporary_repository_root
            .join("game_library")
            .join("gba_bios.bin"),
        [0u8; 16],
    )
    .unwrap();

    temporary_repository_root
}

fn build_test_bitmap_bytes(
    width: usize,
    height: usize,
    bottom_up: bool,
    rgba_pixels: &[[u8; 4]],
) -> Vec<u8> {
    let row_stride = width * 4;
    let pixel_data_size = row_stride * height;
    let pixel_data_offset = 14u32 + 40u32;
    let file_size = pixel_data_offset as usize + pixel_data_size;
    let mut bitmap_bytes = Vec::with_capacity(file_size);

    bitmap_bytes.extend_from_slice(b"BM");
    bitmap_bytes.extend_from_slice(&(file_size as u32).to_le_bytes());
    bitmap_bytes.extend_from_slice(&0u16.to_le_bytes());
    bitmap_bytes.extend_from_slice(&0u16.to_le_bytes());
    bitmap_bytes.extend_from_slice(&pixel_data_offset.to_le_bytes());
    bitmap_bytes.extend_from_slice(&40u32.to_le_bytes());
    bitmap_bytes.extend_from_slice(&(width as i32).to_le_bytes());
    let signed_height = if bottom_up { height as i32 } else { -(height as i32) };
    bitmap_bytes.extend_from_slice(&signed_height.to_le_bytes());
    bitmap_bytes.extend_from_slice(&1u16.to_le_bytes());
    bitmap_bytes.extend_from_slice(&32u16.to_le_bytes());
    bitmap_bytes.extend_from_slice(&0u32.to_le_bytes());
    bitmap_bytes.extend_from_slice(&(pixel_data_size as u32).to_le_bytes());
    bitmap_bytes.extend_from_slice(&0i32.to_le_bytes());
    bitmap_bytes.extend_from_slice(&0i32.to_le_bytes());
    bitmap_bytes.extend_from_slice(&0u32.to_le_bytes());
    bitmap_bytes.extend_from_slice(&0u32.to_le_bytes());

    for row_index in 0..height {
        let source_row_index = if bottom_up { height - row_index - 1 } else { row_index };
        for column_index in 0..width {
            let rgba_pixel = rgba_pixels[(source_row_index * width) + column_index];
            bitmap_bytes.push(rgba_pixel[2]);
            bitmap_bytes.push(rgba_pixel[1]);
            bitmap_bytes.push(rgba_pixel[0]);
            bitmap_bytes.push(rgba_pixel[3]);
        }
    }

    bitmap_bytes
}
