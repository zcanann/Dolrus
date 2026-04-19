use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{SystemTime, UNIX_EPOCH};

use common_errors::DolrusError;
use common_filesystem::GcWiiDiscDiagnosticsManifest;

use super::AppDesktopMainWindowState;
use super::app_desktop_main_window_command_preview::{
    build_active_command_preview_commands_heading, build_active_command_preview_section_heading, build_active_staged_selection_command_preview,
    build_launch_plan_selection_summary_lines, build_main_window_command_lines, build_selected_direct_rom_file_command_preview,
    build_selected_repo_command_preview, build_selection_source_summary_lines,
};
use super::app_desktop_main_window_gc_wii_artifact_open::{AppDesktopMainWindowGcWiiArtifactKind, AppDesktopMainWindowGcWiiOpenTarget};
use super::app_desktop_main_window_gc_wii_diagnostics_execution::AppDesktopMainWindowGcWiiDiagnosticsResult;
use super::app_desktop_main_window_gc_wii_diagnostics_selection::AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection;
use super::app_desktop_main_window_gc_wii_direct_execution::{
    AppDesktopMainWindowGcWiiDirectArtifactKind, AppDesktopMainWindowGcWiiDirectExecutionKind, AppDesktopMainWindowGcWiiDirectExecutionResult,
    gc_wii_direct_boot_state_artifact_file_path, gc_wii_direct_main_dol_step_artifact_file_path,
};
use super::app_desktop_main_window_gc_wii_latest_result::{build_gc_wii_latest_result_manifest_detail, build_gc_wii_latest_result_secondary_detail};
use super::app_desktop_main_window_gc_wii_selection_panel::{build_gc_wii_selection_diagnostics_directory_detail, build_gc_wii_selection_trailing_text};
use super::app_desktop_main_window_launch_execution::{AppDesktopMainWindowLaunchResult, execute_gba_launch_plan_for_native_main_window_with_executor};
use super::app_desktop_main_window_launch_failure::{AppDesktopMainWindowLaunchFailure, build_launch_failure_summary_lines};
use super::app_desktop_main_window_launch_summary::build_launch_result_summary_lines;
use super::app_desktop_main_window_persistence::{
    AppDesktopMainWindowPersistedGcWiiDiagnosticsRecord, AppDesktopMainWindowPersistedLaunchRecord, AppDesktopMainWindowPersistedState,
    load_persisted_main_window_state, save_persisted_main_window_state,
};
use super::app_desktop_main_window_selection_state::{
    AppDesktopMainWindowStagedSelectionSource, build_active_staged_selection_rom_file_paths, build_direct_rom_file_selection_details,
    build_selected_repo_rom_queries, resolve_active_staged_selection_source, retain_existing_direct_rom_file_paths,
    retain_selected_repo_rom_file_paths_in_catalog,
};
use crate::{
    AppDesktopGbaBitmapCapture, AppDesktopGbaBrowseCatalog, AppDesktopGbaBrowseEntry, AppDesktopGbaConsoleLaunchPlan, AppDesktopGbaLaunchPlan,
    AppDesktopGbaRenderOutputKind, AppDesktopGcWiiDiscDiagnosticsOptions, AppDesktopGcWiiDiscDiagnosticsSummary, build_gc_wii_disc_diagnostics_plan,
    load_gba_game_library_browse_catalog, load_gc_wii_disc_diagnostics_summary,
};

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
fn build_selected_repo_rom_queries_use_repo_relative_queries_for_nested_entries() {
    let browse_catalog = build_test_browse_catalog_from_paths(
        Path::new("C:/Projects/Dolrus/game_library/gba/RPG/Camelot/Golden Sun.gba"),
        Path::new("C:/Projects/Dolrus/game_library/gba/Metroid/Metroid Fusion.gba"),
    );
    let selected_repo_rom_file_paths = vec![
        PathBuf::from("C:/Projects/Dolrus/game_library/gba/Metroid/Metroid Fusion.gba"),
        PathBuf::from("C:/Projects/Dolrus/game_library/gba/RPG/Camelot/Golden Sun.gba"),
    ];

    let selected_repo_rom_queries = build_selected_repo_rom_queries(&browse_catalog, &selected_repo_rom_file_paths);

    assert_eq!(selected_repo_rom_queries, vec!["Metroid/Metroid Fusion.gba", "RPG/Camelot/Golden Sun.gba"]);
}

#[test]
fn retain_selected_repo_rom_file_paths_in_catalog_drops_removed_entries_and_preserves_remaining_order() {
    let browse_catalog = AppDesktopGbaBrowseCatalog {
        rom_entries: vec![AppDesktopGbaBrowseEntry {
            cartridge_rom_file_name: "Golden Sun.gba".to_owned(),
            cartridge_rom_query: "Golden Sun.gba".to_owned(),
            cartridge_rom_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
            cartridge_save_file_path: PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.sav"),
            cartridge_save_file_exists: false,
            inspection: None,
            inspection_error_message: None,
        }],
        unavailable_reason: None,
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
fn build_direct_rom_file_selection_details_reports_a_missing_sibling_save() {
    let temporary_repository_root = create_temporary_repository_layout("direct-selection-details-missing-save");
    let rom_file_path = temporary_repository_root
        .join("external-roms")
        .join("Golden Sun.gba");

    fs::create_dir_all(rom_file_path.parent().unwrap()).unwrap();
    fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

    let direct_rom_selection_details = build_direct_rom_file_selection_details(&rom_file_path);

    assert_eq!(direct_rom_selection_details.display_title, "Golden Sun.gba");
    assert_eq!(direct_rom_selection_details.primary_detail, format!("ROM: {}", rom_file_path.display()));
    assert_eq!(
        direct_rom_selection_details.secondary_detail,
        format!("Save: {} (missing)", rom_file_path.with_extension("sav").display())
    );
    assert_eq!(direct_rom_selection_details.trailing_text, "Save missing");
    assert!(!direct_rom_selection_details.save_file_exists);

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn new_loads_gc_wii_repo_disc_entries_from_the_repo_game_library() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-browse-catalog-load");
    let working_directory = temporary_repository_root.join("dolrus");
    let disc_file_path = temporary_repository_root
        .join("game_library")
        .join("Super Mario Sunshine.gcm");

    fs::write(&disc_file_path, [0xC3; 32]).unwrap();
    fs::write(
        temporary_repository_root
            .join("game_library")
            .join("README.txt"),
        [0x01; 8],
    )
    .unwrap();

    let main_window_state = AppDesktopMainWindowState::new(working_directory, build_test_browse_catalog());

    assert_eq!(main_window_state.gc_wii_browse_catalog.disc_entries().len(), 1);
    assert_eq!(
        main_window_state.gc_wii_browse_catalog.disc_entries()[0].disc_file_path(),
        disc_file_path.as_path()
    );
    assert_eq!(main_window_state.gc_wii_browse_catalog.disc_entries()[0].browse_status(), "GameCube");

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn refresh_gc_wii_browse_catalog_reloads_repo_disc_entries() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-browse-catalog-refresh");
    let working_directory = temporary_repository_root.join("dolrus");
    let mut main_window_state = AppDesktopMainWindowState::new(working_directory, build_test_browse_catalog());
    let disc_file_path = temporary_repository_root
        .join("game_library")
        .join("Super Mario Galaxy.iso");

    assert!(
        main_window_state
            .gc_wii_browse_catalog
            .disc_entries()
            .is_empty()
    );

    fs::write(&disc_file_path, [0xD4; 32]).unwrap();

    main_window_state.refresh_gc_wii_browse_catalog().unwrap();

    assert_eq!(main_window_state.gc_wii_browse_catalog.disc_entries().len(), 1);
    assert_eq!(
        main_window_state
            .gc_wii_diagnostics_selection
            .selected_disc_file_path(),
        None
    );
    assert_eq!(
        main_window_state.gc_wii_browse_catalog.disc_entries()[0].disc_file_path(),
        disc_file_path.as_path()
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn refresh_all_browse_catalogs_reloads_gba_and_gc_wii_repo_entries_together() {
    let temporary_repository_root = create_temporary_repository_layout("all-browse-catalog-refresh");
    let working_directory = temporary_repository_root.join("dolrus");
    let mut main_window_state = AppDesktopMainWindowState::new(
        working_directory,
        load_gba_game_library_browse_catalog(&temporary_repository_root.join("dolrus")).unwrap(),
    );
    let gba_rom_file_path = temporary_repository_root
        .join("game_library")
        .join("gba")
        .join("Golden Sun.gba");
    let gc_wii_disc_file_path = temporary_repository_root
        .join("game_library")
        .join("Super Mario Galaxy.iso");

    assert!(main_window_state.browse_catalog.rom_entries().is_empty());
    assert!(
        main_window_state
            .gc_wii_browse_catalog
            .disc_entries()
            .is_empty()
    );

    fs::write(&gba_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    fs::write(&gc_wii_disc_file_path, [0xD4; 32]).unwrap();

    main_window_state.refresh_all_browse_catalogs_or_record_errors();

    assert_eq!(main_window_state.last_error_message, None);
    assert_eq!(main_window_state.last_gc_wii_error_message, None);
    assert_eq!(main_window_state.browse_catalog.rom_entries().len(), 1);
    assert_eq!(
        main_window_state.browse_catalog.rom_entries()[0].cartridge_rom_file_path(),
        gba_rom_file_path.as_path()
    );
    assert_eq!(main_window_state.gc_wii_browse_catalog.disc_entries().len(), 1);
    assert_eq!(
        main_window_state.gc_wii_browse_catalog.disc_entries()[0].disc_file_path(),
        gc_wii_disc_file_path.as_path()
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn refresh_all_browse_catalogs_reloads_supported_non_gba_repo_entries_for_single_game_staging() {
    let temporary_repository_root = create_temporary_repository_layout("all-browse-catalog-supported-extensions");
    let working_directory = temporary_repository_root.join("dolrus");
    let mut main_window_state = AppDesktopMainWindowState::new(
        working_directory,
        load_gba_game_library_browse_catalog(&temporary_repository_root.join("dolrus")).unwrap(),
    );
    let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
    let agb_rom_file_path = gba_game_library_directory.join("Boktai.agb");
    let bin_rom_file_path = gba_game_library_directory.join("WarioWare.bin");

    assert!(main_window_state.browse_catalog.rom_entries().is_empty());

    fs::write(&agb_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    fs::write(&bin_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

    main_window_state.refresh_all_browse_catalogs_or_record_errors();
    main_window_state.add_selected_repo_rom_file_path(&agb_rom_file_path);

    assert_eq!(main_window_state.last_error_message, None);
    assert_eq!(main_window_state.browse_catalog.rom_entries().len(), 2);
    assert_eq!(main_window_state.browse_catalog.rom_entries()[0].cartridge_rom_query(), "Boktai.agb");
    assert_eq!(main_window_state.browse_catalog.rom_entries()[1].cartridge_rom_query(), "WarioWare.bin");
    assert_eq!(main_window_state.selected_repo_rom_file_paths, vec![agb_rom_file_path.clone()]);
    assert_eq!(
        build_selected_repo_rom_queries(&main_window_state.browse_catalog, &main_window_state.selected_repo_rom_file_paths),
        vec!["Boktai.agb"]
    );
    assert_eq!(
        main_window_state.active_staged_selection_source(),
        Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection)
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn select_gc_wii_browse_catalog_disc_toggles_the_current_selection() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-browse-selection-toggle");
    let working_directory = temporary_repository_root.join("dolrus");
    let disc_file_path = temporary_repository_root
        .join("game_library")
        .join("Mario Kart Wii.iso");

    fs::write(&disc_file_path, [0xE5; 32]).unwrap();

    let mut main_window_state = AppDesktopMainWindowState::new(working_directory, build_test_browse_catalog());

    main_window_state.select_gc_wii_browse_catalog_disc(&disc_file_path);
    assert_eq!(
        main_window_state
            .gc_wii_diagnostics_selection
            .selected_disc_file_path(),
        Some(disc_file_path.as_path())
    );

    main_window_state.select_gc_wii_browse_catalog_disc(&disc_file_path);
    assert_eq!(
        main_window_state
            .gc_wii_diagnostics_selection
            .selected_disc_file_path(),
        None
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_direct_rom_file_selection_details_reports_a_present_sibling_save() {
    let temporary_repository_root = create_temporary_repository_layout("direct-selection-details-present-save");
    let rom_file_path = temporary_repository_root
        .join("external-roms")
        .join("Metroid Fusion.gba");
    let save_file_path = rom_file_path.with_extension("sav");

    fs::create_dir_all(rom_file_path.parent().unwrap()).unwrap();
    fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    fs::write(&save_file_path, [0x5A; 32]).unwrap();

    let direct_rom_selection_details = build_direct_rom_file_selection_details(&rom_file_path);

    assert_eq!(direct_rom_selection_details.display_title, "Metroid Fusion.gba");
    assert_eq!(
        direct_rom_selection_details.secondary_detail,
        format!("Save: {} (present)", save_file_path.display())
    );
    assert_eq!(direct_rom_selection_details.trailing_text, "Save present");
    assert!(direct_rom_selection_details.save_file_exists);

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn current_html_viewer_launch_surface_returns_reopen_metadata_for_html_launches() {
    let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    main_window_state.last_launch_result = Some(build_test_html_launch_result());

    assert_eq!(
        main_window_state.current_html_viewer_launch_surface(),
        Some((
            PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"),
            None,
            "Open HTML Viewer",
        ))
    );

    if let Some(last_launch_result) = main_window_state.last_launch_result.as_mut() {
        last_launch_result.opened_html_viewer_file_path = Some(PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"));
        last_launch_result.html_viewer_open_error_message = Some("browser unavailable".to_owned());
    }

    assert_eq!(
        main_window_state.current_html_viewer_launch_surface(),
        Some((
            PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"),
            Some("browser unavailable".to_owned()),
            "Open Viewer Again",
        ))
    );
}

#[test]
fn current_html_viewer_launch_surface_ignores_bitmap_launches() {
    let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    main_window_state.last_launch_result = Some(build_test_launch_result());

    assert_eq!(main_window_state.current_html_viewer_launch_surface(), None);
}

#[test]
fn current_bitmap_capture_launch_surface_returns_reopen_metadata_for_bitmap_launches() {
    let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    main_window_state.last_launch_result = Some(build_test_launch_result());

    assert_eq!(
        main_window_state.current_bitmap_capture_launch_surface(),
        Some((
            PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp"),
            480,
            320,
            None,
            "Open Bitmap Viewer",
        ))
    );

    if let Some(last_launch_result) = main_window_state.last_launch_result.as_mut() {
        last_launch_result.bitmap_viewer_open_error_message = Some("viewer unavailable".to_owned());
    }

    assert_eq!(
        main_window_state.current_bitmap_capture_launch_surface(),
        Some((
            PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp"),
            480,
            320,
            Some("viewer unavailable".to_owned()),
            "Open Bitmap Viewer",
        ))
    );
}

#[test]
fn current_bitmap_capture_launch_surface_ignores_html_launches() {
    let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    main_window_state.last_launch_result = Some(build_test_html_launch_result());

    assert_eq!(main_window_state.current_bitmap_capture_launch_surface(), None);
}

#[test]
fn build_launch_result_summary_lines_reports_bitmap_launch_metadata() {
    assert_eq!(
        build_launch_result_summary_lines(&build_test_launch_result()),
        vec![
            "Last launch: 2 games.".to_owned(),
            "Console 0: C:/Projects/Dolrus/game_library/gba/Golden Sun.gba".to_owned(),
            "Console 1: C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba".to_owned(),
            "Render output (bitmap): C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp".to_owned(),
            "Bitmap capture: 480 x 320 pixels.".to_owned(),
        ]
    );

    let mut failed_launch_result = build_test_launch_result();
    failed_launch_result.bitmap_viewer_open_error_message = Some("viewer unavailable".to_owned());

    assert_eq!(
        build_launch_result_summary_lines(&failed_launch_result),
        vec![
            "Last launch: 2 games.".to_owned(),
            "Console 0: C:/Projects/Dolrus/game_library/gba/Golden Sun.gba".to_owned(),
            "Console 1: C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba".to_owned(),
            "Render output (bitmap): C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp".to_owned(),
            "Bitmap capture: 480 x 320 pixels.".to_owned(),
            "Bitmap viewer open failed: viewer unavailable".to_owned(),
        ]
    );
}

#[test]
fn build_launch_result_summary_lines_reports_html_launch_reopen_state_and_failures() {
    assert_eq!(
        build_launch_result_summary_lines(&build_test_html_launch_result()),
        vec![
            "Last launch: 1 game.".to_owned(),
            "Console 0: C:/Projects/Dolrus/game_library/gba/Golden Sun.gba".to_owned(),
            "Render output (html): C:/Projects/Dolrus/captures/app-desktop-gba-session.html".to_owned(),
            "Browser open: use the Launch Output action to reopen the published viewer.".to_owned(),
        ]
    );

    let mut failed_launch_result = build_test_html_launch_result();
    failed_launch_result.html_viewer_open_error_message = Some("browser unavailable".to_owned());

    assert_eq!(
        build_launch_result_summary_lines(&failed_launch_result),
        vec![
            "Last launch: 1 game.".to_owned(),
            "Console 0: C:/Projects/Dolrus/game_library/gba/Golden Sun.gba".to_owned(),
            "Render output (html): C:/Projects/Dolrus/captures/app-desktop-gba-session.html".to_owned(),
            "Browser open failed: browser unavailable".to_owned(),
        ]
    );
}

#[test]
fn build_launch_result_summary_lines_reports_combined_launch_artifacts() {
    assert_eq!(
        build_launch_result_summary_lines(&build_test_html_and_bitmap_launch_result()),
        vec![
            "Last launch: 1 game.".to_owned(),
            "Console 0: C:/Projects/Dolrus/game_library/gba/Golden Sun.gba".to_owned(),
            "Render output (html): C:/Projects/Dolrus/captures/app-desktop-gba-session.html".to_owned(),
            "Render output (bitmap): C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp".to_owned(),
            "Bitmap capture: 480 x 320 pixels.".to_owned(),
            "Browser open: use the Launch Output action to reopen the published viewer.".to_owned(),
        ]
    );
}

#[test]
fn build_launch_result_summary_lines_include_structured_final_media_rows_from_headless_output() {
    let mut launch_result = build_test_html_and_bitmap_launch_result();
    launch_result.headless_output = [
        "Published frames: 1.",
        "final-media session=77 console=0 kind=GameBoyAdvance boot=SkipBios firmware=none cartridge=Golden Sun source=owner cartridge-source-path=\"C:/Projects/Dolrus/game_library/gba/Golden Sun.gba\" cpu(exec=1,pc=0x08000000,mode=Thumb,priv=System,irq_disabled=0,low_power=none,pending_intr_wait=none) irq(ime=0x0001,ie=0x2001,if=0x0001,postflg=0x01)",
    ]
    .join("\n");

    assert_eq!(
        build_launch_result_summary_lines(&launch_result),
        vec![
            "Last launch: 1 game.".to_owned(),
            "Console 0: C:/Projects/Dolrus/game_library/gba/Golden Sun.gba".to_owned(),
            "Render output (html): C:/Projects/Dolrus/captures/app-desktop-gba-session.html".to_owned(),
            "Render output (bitmap): C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp".to_owned(),
            "Final media console 0: boot=SkipBios firmware=none cartridge=Golden Sun source=owner cartridge-source-path=\"C:/Projects/Dolrus/game_library/gba/Golden Sun.gba\"".to_owned(),
            "CPU / IRQ console 0: cpu(exec=1,pc=0x08000000,mode=Thumb,priv=System,irq_disabled=0,low_power=none,pending_intr_wait=none) irq(ime=0x0001,ie=0x2001,if=0x0001,postflg=0x01)".to_owned(),
            "Bitmap capture: 480 x 320 pixels.".to_owned(),
            "Browser open: use the Launch Output action to reopen the published viewer.".to_owned(),
        ]
    );
}

#[test]
fn build_launch_result_summary_lines_split_structured_final_media_sections_into_separate_rows() {
    let mut launch_result = build_test_html_and_bitmap_launch_result();
    launch_result.headless_output = [
        "Published frames: 1.",
        "final-media session=77 console=0 kind=GameBoyAdvance boot=SkipBios firmware=none cartridge=Golden Sun source=owner cartridge-source-path=\"C:/Projects/Dolrus/game_library/gba/Golden Sun.gba\" display(dispcnt=0x0140,mode=0,frame=0,blank=0,bg=1000,obj=0,win=000,backdrop=0xFFDF,dispstat=0x0008,vcount=79) cpu(exec=1,pc=0x081DA6C4,mode=Thumb,priv=System,irq_disabled=0,low_power=Halt,pending_intr_wait=0x0001) irq(ime=0x0001,ie=0x2001,if=0x0001,postflg=0x01) serial(mode=JoyBus,joybus_control=0x0001,joybus_status=0x0002,joybus_tx=0x00000003) hle=Thumb@0x081DA6C2:VBlankIntrWait(x3) eeprom=(cmd=None,busy=0,settle=0,read_bits_remaining=0,read_bit_addr=0x0000FFC0,write_bit_addr=0x00000000,size=8192B)",
    ]
    .join("\n");

    assert_eq!(
        build_launch_result_summary_lines(&launch_result),
        vec![
            "Last launch: 1 game.".to_owned(),
            "Console 0: C:/Projects/Dolrus/game_library/gba/Golden Sun.gba".to_owned(),
            "Render output (html): C:/Projects/Dolrus/captures/app-desktop-gba-session.html".to_owned(),
            "Render output (bitmap): C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp".to_owned(),
            "Final media console 0: boot=SkipBios firmware=none cartridge=Golden Sun source=owner cartridge-source-path=\"C:/Projects/Dolrus/game_library/gba/Golden Sun.gba\"".to_owned(),
            "Display console 0: display(dispcnt=0x0140,mode=0,frame=0,blank=0,bg=1000,obj=0,win=000,backdrop=0xFFDF,dispstat=0x0008,vcount=79)".to_owned(),
            "CPU / IRQ console 0: cpu(exec=1,pc=0x081DA6C4,mode=Thumb,priv=System,irq_disabled=0,low_power=Halt,pending_intr_wait=0x0001) irq(ime=0x0001,ie=0x2001,if=0x0001,postflg=0x01)".to_owned(),
            "Serial console 0: serial(mode=JoyBus,joybus_control=0x0001,joybus_status=0x0002,joybus_tx=0x00000003)".to_owned(),
            "Recent HLE console 0: hle=Thumb@0x081DA6C2:VBlankIntrWait(x3)".to_owned(),
            "Cartridge hardware console 0: eeprom=(cmd=None,busy=0,settle=0,read_bits_remaining=0,read_bit_addr=0x0000FFC0,write_bit_addr=0x00000000,size=8192B)".to_owned(),
            "Bitmap capture: 480 x 320 pixels.".to_owned(),
            "Browser open: use the Launch Output action to reopen the published viewer.".to_owned(),
        ]
    );
}

#[test]
fn build_launch_result_summary_lines_include_structured_execution_diagnostic_rows_from_headless_output() {
    let mut launch_result = build_test_html_and_bitmap_launch_result();
    launch_result.headless_output = [
        "Published frames: 1.",
        "final-media session=77 console=0 kind=GameBoyAdvance boot=SkipBios firmware=none cartridge=Golden Sun source=owner cartridge-source-path=\"C:/Projects/Dolrus/game_library/gba/Golden Sun.gba\" display(dispcnt=0x0080,mode=0,frame=0,blank=1,bg=0000,obj=0,win=000,backdrop=0x7FFF,dispstat=0x0001,vcount=19) cpu(exec=1,pc=0x08000000,mode=Thumb,priv=System,irq_disabled=0,low_power=none,pending_intr_wait=none)",
        "execution-diag session=77 console=0 registers: r0=0x00000001 r1=0x00000000 cpsr=0x6000001F",
        "execution-diag session=77 console=0 current fetch window (Thumb, current=0x081DA756):",
        "execution-diag session=77 console=0 => 0x081DA756: 0x1C20",
        "execution-diag session=77 console=0 recent data stores:",
        "execution-diag session=77 console=0   Thumb 0x081DA826: store16 0x04000000(DISPCNT) <- 0x00000080",
    ]
    .join("\n");

    assert_eq!(
        build_launch_result_summary_lines(&launch_result),
        vec![
            "Last launch: 1 game.".to_owned(),
            "Console 0: C:/Projects/Dolrus/game_library/gba/Golden Sun.gba".to_owned(),
            "Render output (html): C:/Projects/Dolrus/captures/app-desktop-gba-session.html".to_owned(),
            "Render output (bitmap): C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp".to_owned(),
            "Final media console 0: boot=SkipBios firmware=none cartridge=Golden Sun source=owner cartridge-source-path=\"C:/Projects/Dolrus/game_library/gba/Golden Sun.gba\"".to_owned(),
            "Display console 0: display(dispcnt=0x0080,mode=0,frame=0,blank=1,bg=0000,obj=0,win=000,backdrop=0x7FFF,dispstat=0x0001,vcount=19)".to_owned(),
            "CPU / IRQ console 0: cpu(exec=1,pc=0x08000000,mode=Thumb,priv=System,irq_disabled=0,low_power=none,pending_intr_wait=none)".to_owned(),
            "Execution diag console 0: registers: r0=0x00000001 r1=0x00000000 cpsr=0x6000001F".to_owned(),
            "Execution diag console 0: => 0x081DA756: 0x1C20".to_owned(),
            "Bitmap capture: 480 x 320 pixels.".to_owned(),
            "Browser open: use the Launch Output action to reopen the published viewer.".to_owned(),
        ]
    );
}

#[test]
fn build_launch_failure_summary_lines_reports_attempted_launch_metadata() {
    let launch_plan = build_test_html_launch_result().launch_plan.clone();

    assert_eq!(
        build_launch_failure_summary_lines(&AppDesktopMainWindowLaunchFailure::new("headless bridge failed", Vec::new(), Some(launch_plan),)),
        vec![
            "Last attempt failed for 1 game.".to_owned(),
            "Console 0: C:/Projects/Dolrus/game_library/gba/Golden Sun.gba".to_owned(),
            "Render output (html): C:/Projects/Dolrus/captures/app-desktop-gba-session.html".to_owned(),
            "Reason: headless bridge failed".to_owned(),
            "Retry: available from Output Actions.".to_owned(),
        ]
    );
}

#[test]
fn build_launch_failure_summary_lines_reports_pre_plan_failures() {
    assert_eq!(
        build_launch_failure_summary_lines(&AppDesktopMainWindowLaunchFailure::new(
            "missing BIOS",
            vec![
                PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
                PathBuf::from("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"),
            ],
            None,
        )),
        vec![
            "Last attempt failed for 2 games before a launch plan was built.".to_owned(),
            "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba".to_owned(),
            "C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba".to_owned(),
            "Reason: missing BIOS".to_owned(),
            "Retry: unavailable because the attempt did not produce a reusable launch plan.".to_owned(),
        ]
    );
}

#[test]
fn record_failed_launch_attempt_tracks_the_latest_launch_failure_without_dropping_the_last_success() {
    let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    let last_successful_launch_result = build_test_launch_result();
    let attempted_launch_plan = build_test_html_launch_result().launch_plan.clone();
    main_window_state.main_window_state_file_path = None;
    main_window_state.last_launch_result = Some(last_successful_launch_result.clone());

    main_window_state.record_failed_launch_attempt("headless bridge failed".to_owned(), Some(attempted_launch_plan.clone()));

    assert_eq!(main_window_state.last_error_message.as_deref(), Some("headless bridge failed"));
    assert_eq!(
        main_window_state.last_launch_failure,
        Some(AppDesktopMainWindowLaunchFailure::new(
            "headless bridge failed",
            vec![PathBuf::from(
                "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"
            )],
            Some(attempted_launch_plan),
        ))
    );
    assert_eq!(main_window_state.last_launch_result, Some(last_successful_launch_result));
}

#[test]
fn poll_pending_launch_result_clears_a_stale_launch_failure_after_success() {
    let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    let (launch_result_sender, launch_result_receiver) = std::sync::mpsc::channel();
    main_window_state.main_window_state_file_path = None;
    main_window_state.last_launch_failure = Some(AppDesktopMainWindowLaunchFailure::new(
        "stale failure",
        vec![PathBuf::from(
            "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba",
        )],
        Some(build_test_html_launch_result().launch_plan.clone()),
    ));
    main_window_state.pending_launch_receiver = Some(launch_result_receiver);
    launch_result_sender
        .send(Ok(build_test_launch_result()))
        .unwrap();

    main_window_state.poll_pending_launch_result(&eframe::egui::Context::default());

    assert_eq!(main_window_state.last_launch_failure, None);
    assert_eq!(main_window_state.last_error_message, None);
    assert_eq!(main_window_state.last_launch_result, Some(build_test_launch_result()));
}

#[test]
fn resolve_active_staged_selection_source_prefers_the_explicit_active_source_when_both_are_staged() {
    assert_eq!(
        resolve_active_staged_selection_source(Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles), true, true),
        Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles)
    );
}

#[test]
fn reopen_last_html_viewer_output_with_opener_updates_the_last_launch_result_on_success() {
    let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    main_window_state.main_window_state_file_path = None;
    main_window_state.last_launch_result = Some(build_test_html_launch_result());
    main_window_state.last_error_message = Some("stale error".to_owned());

    main_window_state.reopen_last_html_viewer_output_with_opener(|working_directory, html_viewer_file_path| {
        assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
        assert_eq!(html_viewer_file_path, Path::new("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"));
        Ok(PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"))
    });

    assert_eq!(main_window_state.last_error_message, None);
    let last_launch_result = main_window_state.last_launch_result.as_ref().unwrap();
    assert_eq!(
        last_launch_result.opened_html_viewer_file_path,
        Some(PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"))
    );
    assert_eq!(last_launch_result.html_viewer_open_error_message, None);
}

#[test]
fn reopen_last_html_viewer_output_with_opener_records_browser_failures_without_setting_a_global_error() {
    let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    main_window_state.main_window_state_file_path = None;
    main_window_state.last_launch_result = Some(build_test_html_launch_result());
    main_window_state.last_error_message = Some("stale error".to_owned());

    main_window_state.reopen_last_html_viewer_output_with_opener(|working_directory, html_viewer_file_path| {
        assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
        assert_eq!(html_viewer_file_path, Path::new("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"));
        Err(DolrusError::new("browser unavailable"))
    });

    assert_eq!(main_window_state.last_error_message, None);
    let last_launch_result = main_window_state.last_launch_result.as_ref().unwrap();
    assert_eq!(last_launch_result.opened_html_viewer_file_path, None);
    assert_eq!(last_launch_result.html_viewer_open_error_message.as_deref(), Some("browser unavailable"));
}

#[test]
fn open_last_bitmap_capture_in_native_viewer_with_dependencies_clears_stale_errors_on_success() {
    let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    main_window_state.main_window_state_file_path = None;
    main_window_state.last_launch_result = Some(build_test_launch_result());
    main_window_state.last_error_message = Some("stale error".to_owned());
    if let Some(last_launch_result) = main_window_state.last_launch_result.as_mut() {
        last_launch_result.bitmap_viewer_open_error_message = Some("stale viewer error".to_owned());
    }

    main_window_state.open_last_bitmap_capture_in_native_viewer_with_dependencies(
        || Ok(PathBuf::from("C:/Projects/Dolrus/dolrus/target/debug/app-desktop.exe")),
        |current_executable_path, bitmap_file_path| {
            assert_eq!(current_executable_path, Path::new("C:/Projects/Dolrus/dolrus/target/debug/app-desktop.exe"));
            assert_eq!(bitmap_file_path, Path::new("C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp"));
            Ok("spawned viewer".to_owned())
        },
    );

    assert_eq!(main_window_state.last_error_message, None);
    assert_eq!(
        main_window_state
            .last_launch_result
            .as_ref()
            .unwrap()
            .bitmap_viewer_open_error_message,
        None
    );
}

#[test]
fn open_last_bitmap_capture_in_native_viewer_with_dependencies_records_spawn_failures_without_setting_a_global_error() {
    let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    main_window_state.main_window_state_file_path = None;
    main_window_state.last_launch_result = Some(build_test_launch_result());
    main_window_state.last_error_message = Some("stale error".to_owned());

    main_window_state.open_last_bitmap_capture_in_native_viewer_with_dependencies(
        || Ok(PathBuf::from("C:/Projects/Dolrus/dolrus/target/debug/app-desktop.exe")),
        |_current_executable_path, _bitmap_file_path| Err(DolrusError::new("viewer unavailable")),
    );

    assert_eq!(main_window_state.last_error_message, None);
    assert_eq!(
        main_window_state
            .last_launch_result
            .as_ref()
            .unwrap()
            .bitmap_viewer_open_error_message
            .as_deref(),
        Some("viewer unavailable")
    );
}

#[test]
fn open_last_gc_wii_target_with_opener_uses_the_selected_bundle_file_path() {
    let temporary_repository_root = create_temporary_repository_layout("open-gc-wii-artifact");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    main_window_state.main_window_state_file_path = None;
    main_window_state.last_gc_wii_diagnostics_result = Some(build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "open-gc-wii-artifact",
        PathBuf::from("C:/roms/Mario Galaxy.iso"),
        None,
        "C:/captures/open-gc-wii-artifact",
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    ));
    main_window_state.last_gc_wii_error_message = Some("stale error".to_owned());
    let expected_boot_state_path = main_window_state
        .last_gc_wii_diagnostics_result
        .as_ref()
        .unwrap()
        .diagnostics_manifest
        .boot_state_json_path();

    main_window_state.open_last_gc_wii_target_with_opener(
        AppDesktopMainWindowGcWiiOpenTarget::Artifact(AppDesktopMainWindowGcWiiArtifactKind::BootState),
        |working_directory, artifact_file_path| {
            assert_eq!(working_directory, temporary_repository_root.join("dolrus").as_path());
            assert_eq!(artifact_file_path, expected_boot_state_path.as_path());
            Ok(artifact_file_path.to_path_buf())
        },
    );

    assert_eq!(main_window_state.last_gc_wii_error_message, None);

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn open_last_gc_wii_target_with_opener_records_artifact_open_failures() {
    let temporary_repository_root = create_temporary_repository_layout("open-gc-wii-artifact-failure");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    main_window_state.main_window_state_file_path = None;
    main_window_state.last_gc_wii_diagnostics_result = Some(build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "open-gc-wii-artifact-failure",
        PathBuf::from("C:/roms/Mario Galaxy.iso"),
        None,
        "C:/captures/open-gc-wii-artifact-failure",
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    ));

    main_window_state.open_last_gc_wii_target_with_opener(
        AppDesktopMainWindowGcWiiOpenTarget::Artifact(AppDesktopMainWindowGcWiiArtifactKind::Manifest),
        |_working_directory, _artifact_file_path| Err(DolrusError::new("application unavailable")),
    );

    assert_eq!(
        main_window_state.last_gc_wii_error_message.as_deref(),
        Some("app-desktop could not open the GC/Wii diagnostics manifest: application unavailable")
    );
    assert!(main_window_state.last_gc_wii_diagnostics_result.is_some());

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn open_last_gc_wii_target_with_opener_uses_the_persisted_bundle_directory_path() {
    let temporary_repository_root = create_temporary_repository_layout("open-gc-wii-diagnostics-directory");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    main_window_state.main_window_state_file_path = None;
    main_window_state.last_gc_wii_diagnostics_result = Some(build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "open-gc-wii-diagnostics-directory",
        PathBuf::from("C:/roms/Mario Galaxy.iso"),
        None,
        "C:/captures/open-gc-wii-diagnostics-directory",
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    ));
    main_window_state.last_gc_wii_error_message = Some("stale error".to_owned());
    let expected_diagnostics_directory_path = main_window_state
        .last_gc_wii_diagnostics_result
        .as_ref()
        .unwrap()
        .diagnostics_manifest
        .diagnostics_directory_path()
        .to_path_buf();

    main_window_state.open_last_gc_wii_target_with_opener(
        AppDesktopMainWindowGcWiiOpenTarget::DiagnosticsDirectory,
        |working_directory, diagnostics_directory_path| {
            assert_eq!(working_directory, temporary_repository_root.join("dolrus").as_path());
            assert_eq!(diagnostics_directory_path, expected_diagnostics_directory_path.as_path());
            Ok(diagnostics_directory_path.to_path_buf())
        },
    );

    assert_eq!(main_window_state.last_gc_wii_error_message, None);

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn open_last_gc_wii_target_with_opener_records_directory_open_failures() {
    let temporary_repository_root = create_temporary_repository_layout("open-gc-wii-diagnostics-directory-failure");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    main_window_state.main_window_state_file_path = None;
    main_window_state.last_gc_wii_diagnostics_result = Some(build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "open-gc-wii-diagnostics-directory-failure",
        PathBuf::from("C:/roms/Mario Galaxy.iso"),
        None,
        "C:/captures/open-gc-wii-diagnostics-directory-failure",
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    ));

    main_window_state.open_last_gc_wii_target_with_opener(
        AppDesktopMainWindowGcWiiOpenTarget::DiagnosticsDirectory,
        |_working_directory, _diagnostics_directory_path| Err(DolrusError::new("directory opener unavailable")),
    );

    assert_eq!(
        main_window_state.last_gc_wii_error_message.as_deref(),
        Some("app-desktop could not open the GC/Wii diagnostics directory: directory opener unavailable")
    );
    assert!(main_window_state.last_gc_wii_diagnostics_result.is_some());

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn open_last_gc_wii_direct_artifact_with_opener_uses_the_latest_boot_state_artifact_path() {
    let temporary_repository_root = create_temporary_repository_layout("open-gc-wii-direct-boot-state-artifact");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    let direct_boot_state_artifact_file_path = temporary_repository_root
        .join("captures")
        .join("open-gc-wii-direct-boot-state-artifact")
        .join("direct-boot-state.json");
    fs::create_dir_all(direct_boot_state_artifact_file_path.parent().unwrap()).unwrap();
    fs::write(&direct_boot_state_artifact_file_path, "{}").unwrap();
    main_window_state.last_gc_wii_direct_boot_state_artifact_file_path = Some(direct_boot_state_artifact_file_path.clone());
    main_window_state.last_gc_wii_error_message = Some("stale error".to_owned());

    main_window_state.open_last_gc_wii_direct_artifact_with_opener(
        AppDesktopMainWindowGcWiiDirectArtifactKind::BootState,
        |working_directory, artifact_file_path| {
            assert_eq!(working_directory, temporary_repository_root.join("dolrus").as_path());
            assert_eq!(artifact_file_path, direct_boot_state_artifact_file_path.as_path());
            Ok(artifact_file_path.to_path_buf())
        },
    );

    assert_eq!(main_window_state.last_gc_wii_error_message, None);

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn open_last_gc_wii_direct_artifact_with_opener_uses_the_latest_main_dol_artifact_path() {
    let temporary_repository_root = create_temporary_repository_layout("open-gc-wii-direct-main-dol-artifact");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    let direct_main_dol_artifact_file_path = temporary_repository_root
        .join("captures")
        .join("open-gc-wii-direct-main-dol-artifact")
        .join("direct-main-dol-step.json");
    fs::create_dir_all(direct_main_dol_artifact_file_path.parent().unwrap()).unwrap();
    fs::write(&direct_main_dol_artifact_file_path, "{}").unwrap();
    main_window_state.last_gc_wii_direct_main_dol_step_artifact_file_path = Some(direct_main_dol_artifact_file_path.clone());
    main_window_state.last_gc_wii_error_message = Some("stale error".to_owned());

    main_window_state.open_last_gc_wii_direct_artifact_with_opener(
        AppDesktopMainWindowGcWiiDirectArtifactKind::MainDolStep,
        |working_directory, artifact_file_path| {
            assert_eq!(working_directory, temporary_repository_root.join("dolrus").as_path());
            assert_eq!(artifact_file_path, direct_main_dol_artifact_file_path.as_path());
            Ok(artifact_file_path.to_path_buf())
        },
    );

    assert_eq!(main_window_state.last_gc_wii_error_message, None);

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn open_last_gc_wii_direct_artifact_with_opener_records_boot_state_open_failures() {
    let temporary_repository_root = create_temporary_repository_layout("open-gc-wii-direct-boot-state-artifact-failure");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    let direct_boot_state_artifact_file_path = temporary_repository_root
        .join("captures")
        .join("open-gc-wii-direct-boot-state-artifact-failure")
        .join("direct-boot-state.json");
    main_window_state.last_gc_wii_direct_boot_state_artifact_file_path = Some(direct_boot_state_artifact_file_path);

    main_window_state.open_last_gc_wii_direct_artifact_with_opener(
        AppDesktopMainWindowGcWiiDirectArtifactKind::BootState,
        |_working_directory, _artifact_file_path| Err(DolrusError::new("application unavailable")),
    );

    assert_eq!(
        main_window_state.last_gc_wii_error_message.as_deref(),
        Some("app-desktop could not open the GC/Wii direct boot-state artifact: application unavailable")
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn open_last_gc_wii_direct_artifact_with_opener_records_main_dol_open_failures() {
    let temporary_repository_root = create_temporary_repository_layout("open-gc-wii-direct-main-dol-artifact-failure");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    let direct_main_dol_artifact_file_path = temporary_repository_root
        .join("captures")
        .join("open-gc-wii-direct-main-dol-artifact-failure")
        .join("direct-main-dol-step.json");
    main_window_state.last_gc_wii_direct_main_dol_step_artifact_file_path = Some(direct_main_dol_artifact_file_path);

    main_window_state.open_last_gc_wii_direct_artifact_with_opener(
        AppDesktopMainWindowGcWiiDirectArtifactKind::MainDolStep,
        |_working_directory, _artifact_file_path| Err(DolrusError::new("application unavailable")),
    );

    assert_eq!(
        main_window_state.last_gc_wii_error_message.as_deref(),
        Some("app-desktop could not open the GC/Wii direct main-DOL artifact: application unavailable")
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_last_gc_wii_diagnostics_plan_for_rerun_returns_the_persisted_plan_without_a_live_selection() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-rerun-plan");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    main_window_state.main_window_state_file_path = None;
    main_window_state.last_gc_wii_diagnostics_result = Some(build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "gc-wii-rerun-plan",
        PathBuf::from("C:/roms/Mario Galaxy.iso"),
        Some(PathBuf::from("C:/roms/gc-ipl.bin")),
        "C:/captures/gc-wii-rerun-plan",
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    ));

    let rerun_plan = main_window_state
        .build_last_gc_wii_diagnostics_plan_for_rerun()
        .unwrap();

    assert_eq!(
        rerun_plan,
        main_window_state
            .last_gc_wii_diagnostics_result
            .as_ref()
            .unwrap()
            .diagnostics_plan
    );
    assert_eq!(
        main_window_state
            .gc_wii_diagnostics_selection
            .selected_disc_file_path(),
        None
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_last_failed_gba_launch_plan_for_retry_prefers_the_failed_attempt_over_the_last_success() {
    let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    let last_successful_launch_plan = build_test_launch_result().launch_plan;
    let failed_attempt_launch_plan = build_test_html_launch_result().launch_plan;
    main_window_state.main_window_state_file_path = None;
    main_window_state.last_launch_result = Some(AppDesktopMainWindowLaunchResult {
        launch_plan: last_successful_launch_plan,
        ..build_test_launch_result()
    });
    main_window_state.last_launch_failure = Some(AppDesktopMainWindowLaunchFailure::new(
        "headless bridge failed",
        vec![PathBuf::from(
            "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba",
        )],
        Some(failed_attempt_launch_plan.clone()),
    ));

    let retry_plan = main_window_state
        .build_last_failed_gba_launch_plan_for_retry()
        .unwrap();

    assert_eq!(retry_plan, failed_attempt_launch_plan);
}

#[test]
fn build_current_gc_wii_diagnostics_plan_comparison_summary_reports_a_matching_live_selection() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-selection-match");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    main_window_state.main_window_state_file_path = None;
    let mut diagnostics_result = build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "gc-wii-selection-match",
        PathBuf::from("C:/roms/Mario Galaxy.iso"),
        Some(PathBuf::from("C:/roms/gc-ipl.bin")),
        "C:/captures/gc-wii-selection-match",
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    );
    diagnostics_result.diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
        &temporary_repository_root.join("dolrus"),
        &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Mario Galaxy.iso")).with_gamecube_ipl_file_path(PathBuf::from("C:/roms/gc-ipl.bin")),
    )
    .unwrap();
    main_window_state.last_gc_wii_diagnostics_result = Some(diagnostics_result);
    main_window_state.set_selected_gc_wii_disc_file_path(PathBuf::from("C:/roms/Mario Galaxy.iso"));
    main_window_state.set_selected_gamecube_ipl_file_path(PathBuf::from("C:/roms/gc-ipl.bin"));

    let comparison_summary = main_window_state
        .build_current_gc_wii_diagnostics_plan_comparison_summary()
        .unwrap();

    assert_eq!(
        comparison_summary.primary_detail,
        "Current dock selection matches the latest successful diagnostics plan."
    );
    assert_eq!(
        comparison_summary.secondary_detail.as_deref(),
        Some("Run, Run Again, and copied commands all target the same disc and bundle settings.")
    );
    assert_eq!(comparison_summary.trailing_text, "Matches");
    assert!(comparison_summary.is_ok);

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_current_gc_wii_diagnostics_plan_comparison_summary_reports_a_matching_live_selection_when_stale_last_result_paths_recover_to_the_current_repo() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-selection-match-stale-paths");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    main_window_state.main_window_state_file_path = None;
    let recovered_disc_file_path = temporary_repository_root.join("discs").join("Mario Galaxy.iso");
    let recovered_ipl_file_path = temporary_repository_root.join("bios").join("gc-ipl.bin");
    let recovered_diagnostics_directory_path = temporary_repository_root
        .join("captures")
        .join("app-desktop-gc-wii-disc-diagnostics");
    let stale_disc_file_path = PathBuf::from("X:/old-root/discs/Mario Galaxy.iso");
    let stale_ipl_file_path = PathBuf::from("X:/old-root/bios/gc-ipl.bin");
    let stale_diagnostics_directory_path = PathBuf::from("X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics");
    fs::create_dir_all(recovered_disc_file_path.parent().unwrap()).unwrap();
    fs::create_dir_all(recovered_ipl_file_path.parent().unwrap()).unwrap();
    fs::create_dir_all(&recovered_diagnostics_directory_path).unwrap();
    fs::write(&recovered_disc_file_path, [0x00; 32]).unwrap();
    fs::write(&recovered_ipl_file_path, [0x11; 32]).unwrap();

    let mut diagnostics_result = build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "gc-wii-selection-match-stale-paths",
        stale_disc_file_path.clone(),
        Some(stale_ipl_file_path.clone()),
        &recovered_diagnostics_directory_path.display().to_string(),
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    );
    diagnostics_result.diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
        &temporary_repository_root.join("dolrus"),
        &AppDesktopGcWiiDiscDiagnosticsOptions::new(stale_disc_file_path)
            .with_gamecube_ipl_file_path(stale_ipl_file_path)
            .with_diagnostics_directory_path(stale_diagnostics_directory_path),
    )
    .unwrap();
    main_window_state.last_gc_wii_diagnostics_result = Some(diagnostics_result);
    main_window_state.set_selected_gc_wii_disc_file_path(recovered_disc_file_path);
    main_window_state.set_selected_gamecube_ipl_file_path(recovered_ipl_file_path);

    let comparison_summary = main_window_state
        .build_current_gc_wii_diagnostics_plan_comparison_summary()
        .unwrap();

    assert_eq!(
        comparison_summary.primary_detail,
        "Current dock selection matches the latest successful diagnostics plan."
    );
    assert_eq!(
        comparison_summary.secondary_detail.as_deref(),
        Some("Run, Run Again, and copied commands all target the same disc and bundle settings.")
    );
    assert_eq!(comparison_summary.trailing_text, "Matches");
    assert!(comparison_summary.is_ok);

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_current_gc_wii_diagnostics_plan_comparison_summary_reports_a_missing_live_selection() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-selection-missing");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    main_window_state.main_window_state_file_path = None;
    main_window_state.last_gc_wii_diagnostics_result = Some(build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "gc-wii-selection-missing",
        PathBuf::from("C:/roms/Mario Galaxy.iso"),
        None,
        "C:/captures/gc-wii-selection-missing",
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    ));

    let comparison_summary = main_window_state
        .build_current_gc_wii_diagnostics_plan_comparison_summary()
        .unwrap();

    assert_eq!(comparison_summary.trailing_text, "No live selection");
    assert!(!comparison_summary.is_ok);
    assert!(
        comparison_summary
            .primary_detail
            .contains("Run Again will reuse the latest successful diagnostics plan.")
    );
    assert_eq!(comparison_summary.secondary_detail.as_deref(), Some("Last disc: C:/roms/Mario Galaxy.iso"));

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_current_gc_wii_diagnostics_plan_comparison_summary_recovers_the_last_disc_display_for_a_missing_live_selection() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-selection-missing-stale-last-disc");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    main_window_state.main_window_state_file_path = None;
    let recovered_disc_file_path = temporary_repository_root.join("discs").join("Mario Galaxy.iso");
    let recovered_diagnostics_directory_path = temporary_repository_root
        .join("captures")
        .join("app-desktop-gc-wii-disc-diagnostics");
    let stale_disc_file_path = PathBuf::from("X:/old-root/discs/Mario Galaxy.iso");
    let stale_diagnostics_directory_path = PathBuf::from("X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics");
    fs::create_dir_all(recovered_disc_file_path.parent().unwrap()).unwrap();
    fs::create_dir_all(&recovered_diagnostics_directory_path).unwrap();
    fs::write(&recovered_disc_file_path, [0x00; 32]).unwrap();

    let mut diagnostics_result = build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "gc-wii-selection-missing-stale-last-disc",
        stale_disc_file_path.clone(),
        None,
        &recovered_diagnostics_directory_path.display().to_string(),
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    );
    diagnostics_result.diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
        &temporary_repository_root.join("dolrus"),
        &AppDesktopGcWiiDiscDiagnosticsOptions::new(stale_disc_file_path).with_diagnostics_directory_path(stale_diagnostics_directory_path),
    )
    .unwrap();
    main_window_state.last_gc_wii_diagnostics_result = Some(diagnostics_result);

    let comparison_summary = main_window_state
        .build_current_gc_wii_diagnostics_plan_comparison_summary()
        .unwrap();
    let expected_last_disc_detail = format!("Last disc: {}", recovered_disc_file_path.display());

    assert_eq!(comparison_summary.secondary_detail.as_deref(), Some(expected_last_disc_detail.as_str()));

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_current_gc_wii_diagnostics_plan_comparison_summary_lists_changed_fields() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-selection-different");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    main_window_state.main_window_state_file_path = None;
    let mut diagnostics_result = build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "gc-wii-selection-different",
        PathBuf::from("C:/roms/Mario Galaxy.iso"),
        None,
        "C:/captures/gc-wii-selection-different",
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    );
    diagnostics_result.diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
        &temporary_repository_root.join("dolrus"),
        &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Mario Galaxy.iso")),
    )
    .unwrap();
    main_window_state.last_gc_wii_diagnostics_result = Some(diagnostics_result);
    main_window_state.set_selected_gc_wii_disc_file_path(PathBuf::from("C:/roms/Wind Waker.gcm"));
    main_window_state.set_gc_wii_main_dol_instruction_count(18);
    main_window_state.gc_wii_common_key_input_index = 1;
    main_window_state.gc_wii_common_key_input_hex = "42424242424242424242424242424242".to_owned();
    main_window_state.add_or_update_gc_wii_common_key_from_input();

    let comparison_summary = main_window_state
        .build_current_gc_wii_diagnostics_plan_comparison_summary()
        .unwrap();

    assert_eq!(comparison_summary.trailing_text, "3 changed");
    assert!(!comparison_summary.is_ok);
    assert_eq!(
        comparison_summary.secondary_detail.as_deref(),
        Some(
            "Changed: disc, main-DOL instructions, Wii common keys. Run Current Selection uses the live dock state; Run Again reuses the latest successful bundle."
        )
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_gc_wii_latest_result_details_recover_stale_repo_relative_bundle_paths() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-latest-result-details-stale-paths");
    let working_directory = temporary_repository_root.join("dolrus");
    let recovered_diagnostics_directory_path = temporary_repository_root
        .join("captures")
        .join("gc-wii-gc-wii-latest-result-details-stale-paths");
    let mut diagnostics_result = build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "gc-wii-latest-result-details-stale-paths",
        PathBuf::from("C:/roms/Mario Galaxy.iso"),
        None,
        &recovered_diagnostics_directory_path.display().to_string(),
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    );
    diagnostics_result
        .diagnostics_manifest
        .diagnostics_directory_path = "X:/old-root/captures/gc-wii-gc-wii-latest-result-details-stale-paths".to_owned();

    assert_eq!(
        build_gc_wii_latest_result_secondary_detail(&working_directory, &diagnostics_result),
        format!("Disc ID: RMGE01 | Diagnostics Directory: {}", recovered_diagnostics_directory_path.display())
    );
    assert_eq!(
        build_gc_wii_latest_result_manifest_detail(&working_directory, &diagnostics_result),
        format!(
            "Manifest: {}",
            recovered_diagnostics_directory_path
                .join("manifest.json")
                .display()
        )
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_gc_wii_latest_result_actions_offer_run_current_selection_when_the_live_selection_differs() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-latest-result-actions-different");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    main_window_state.main_window_state_file_path = None;
    main_window_state.last_gc_wii_diagnostics_result = Some(build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "gc-wii-latest-result-actions-different",
        PathBuf::from("C:/roms/Mario Galaxy.iso"),
        None,
        "C:/captures/gc-wii-latest-result-actions-different",
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    ));
    main_window_state.set_selected_gc_wii_disc_file_path(PathBuf::from("C:/roms/Wind Waker.gcm"));

    let action_labels = main_window_state
        .build_gc_wii_latest_result_actions(false)
        .into_iter()
        .map(|action| action.label)
        .collect::<Vec<_>>();

    assert_eq!(action_labels, vec!["Run Current Selection", "Run Again"]);

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_gc_wii_latest_result_actions_skip_run_current_selection_without_a_live_disc() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-latest-result-actions-missing-live");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    main_window_state.main_window_state_file_path = None;
    main_window_state.last_gc_wii_diagnostics_result = Some(build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "gc-wii-latest-result-actions-missing-live",
        PathBuf::from("C:/roms/Mario Galaxy.iso"),
        None,
        "C:/captures/gc-wii-latest-result-actions-missing-live",
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    ));

    let action_labels = main_window_state
        .build_gc_wii_latest_result_actions(false)
        .into_iter()
        .map(|action| action.label)
        .collect::<Vec<_>>();

    assert_eq!(action_labels, vec!["Run Again"]);

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_gc_wii_latest_result_actions_skip_run_current_selection_when_the_live_selection_matches() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-latest-result-actions-match");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    main_window_state.main_window_state_file_path = None;
    let matching_disc_file_path = PathBuf::from("C:/roms/Mario Galaxy.iso");
    let matching_ipl_file_path = PathBuf::from("C:/roms/gc-ipl.bin");
    let mut diagnostics_result = build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "gc-wii-latest-result-actions-match",
        matching_disc_file_path.clone(),
        Some(matching_ipl_file_path.clone()),
        "C:/captures/gc-wii-latest-result-actions-match",
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    );
    diagnostics_result.diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
        &temporary_repository_root.join("dolrus"),
        &AppDesktopGcWiiDiscDiagnosticsOptions::new(matching_disc_file_path.clone()).with_gamecube_ipl_file_path(matching_ipl_file_path.clone()),
    )
    .unwrap();
    main_window_state.last_gc_wii_diagnostics_result = Some(diagnostics_result);
    main_window_state.set_selected_gc_wii_disc_file_path(matching_disc_file_path);
    main_window_state.set_selected_gamecube_ipl_file_path(matching_ipl_file_path);

    let action_labels = main_window_state
        .build_gc_wii_latest_result_actions(false)
        .into_iter()
        .map(|action| action.label)
        .collect::<Vec<_>>();

    assert_eq!(action_labels, vec!["Run Again"]);

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_gc_wii_latest_result_actions_skip_run_current_selection_when_stale_last_result_paths_recover_to_the_live_selection() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-latest-result-actions-stale-match");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    main_window_state.main_window_state_file_path = None;
    let recovered_disc_file_path = temporary_repository_root.join("discs").join("Mario Galaxy.iso");
    let recovered_ipl_file_path = temporary_repository_root.join("bios").join("gc-ipl.bin");
    let recovered_diagnostics_directory_path = temporary_repository_root
        .join("captures")
        .join("app-desktop-gc-wii-disc-diagnostics");
    let stale_disc_file_path = PathBuf::from("X:/old-root/discs/Mario Galaxy.iso");
    let stale_ipl_file_path = PathBuf::from("X:/old-root/bios/gc-ipl.bin");
    let stale_diagnostics_directory_path = PathBuf::from("X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics");
    fs::create_dir_all(recovered_disc_file_path.parent().unwrap()).unwrap();
    fs::create_dir_all(recovered_ipl_file_path.parent().unwrap()).unwrap();
    fs::create_dir_all(&recovered_diagnostics_directory_path).unwrap();
    fs::write(&recovered_disc_file_path, [0x00; 32]).unwrap();
    fs::write(&recovered_ipl_file_path, [0x11; 32]).unwrap();

    let mut diagnostics_result = build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "gc-wii-latest-result-actions-stale-match",
        stale_disc_file_path.clone(),
        Some(stale_ipl_file_path.clone()),
        &recovered_diagnostics_directory_path.display().to_string(),
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    );
    diagnostics_result.diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
        &temporary_repository_root.join("dolrus"),
        &AppDesktopGcWiiDiscDiagnosticsOptions::new(stale_disc_file_path)
            .with_gamecube_ipl_file_path(stale_ipl_file_path)
            .with_diagnostics_directory_path(stale_diagnostics_directory_path),
    )
    .unwrap();
    main_window_state.last_gc_wii_diagnostics_result = Some(diagnostics_result);
    main_window_state.set_selected_gc_wii_disc_file_path(recovered_disc_file_path);
    main_window_state.set_selected_gamecube_ipl_file_path(recovered_ipl_file_path);

    let action_labels = main_window_state
        .build_gc_wii_latest_result_actions(false)
        .into_iter()
        .map(|action| action.label)
        .collect::<Vec<_>>();

    assert_eq!(action_labels, vec!["Run Again"]);

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_gc_wii_selection_diagnostics_directory_detail_prefers_the_live_plan() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-selection-directory-live-plan");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    main_window_state.main_window_state_file_path = None;
    let selected_disc_file_path = PathBuf::from("C:/roms/Mario Galaxy.iso");
    main_window_state.set_selected_gc_wii_disc_file_path(selected_disc_file_path.clone());
    main_window_state.last_gc_wii_diagnostics_result = Some(build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "gc-wii-selection-directory-live-plan",
        PathBuf::from("C:/roms/Old Result.iso"),
        None,
        "C:/captures/old-result",
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    ));

    let directory_detail = build_gc_wii_selection_diagnostics_directory_detail(&main_window_state);
    let expected_plan = build_gc_wii_disc_diagnostics_plan(
        &temporary_repository_root.join("dolrus"),
        &AppDesktopGcWiiDiscDiagnosticsOptions::new(selected_disc_file_path),
    )
    .unwrap();

    assert_eq!(
        directory_detail,
        format!("Diagnostics Directory: {}", expected_plan.diagnostics_directory_path().display())
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_gc_wii_selection_diagnostics_directory_detail_falls_back_to_the_last_successful_bundle() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-selection-directory-last-result");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    main_window_state.main_window_state_file_path = None;
    let last_result = build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "gc-wii-selection-directory-last-result",
        PathBuf::from("C:/roms/Mario Galaxy.iso"),
        None,
        "C:/captures/gc-wii-selection-directory-last-result",
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    );
    let expected_directory_path = last_result
        .diagnostics_plan
        .diagnostics_directory_path()
        .to_path_buf();
    main_window_state.last_gc_wii_diagnostics_result = Some(last_result);

    let directory_detail = build_gc_wii_selection_diagnostics_directory_detail(&main_window_state);

    assert_eq!(directory_detail, format!("Diagnostics Directory: {}", expected_directory_path.display()));

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_gc_wii_selection_trailing_text_reports_running_when_a_background_task_is_active() {
    let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    let (_sender, receiver) = mpsc::channel();
    main_window_state.pending_gc_wii_diagnostics_receiver = Some(receiver);

    assert_eq!(build_gc_wii_selection_trailing_text(&main_window_state), "Running");
}

#[test]
fn build_gc_wii_selection_trailing_text_reports_ready_when_the_live_selection_matches_the_last_result() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-selection-trailing-ready");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    main_window_state.main_window_state_file_path = None;
    let matching_disc_file_path = PathBuf::from("C:/roms/Mario Galaxy.iso");
    let matching_ipl_file_path = PathBuf::from("C:/roms/gc-ipl.bin");
    let mut diagnostics_result = build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "gc-wii-selection-trailing-ready",
        matching_disc_file_path.clone(),
        Some(matching_ipl_file_path.clone()),
        "C:/captures/gc-wii-selection-trailing-ready",
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    );
    diagnostics_result.diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
        &temporary_repository_root.join("dolrus"),
        &AppDesktopGcWiiDiscDiagnosticsOptions::new(matching_disc_file_path.clone()).with_gamecube_ipl_file_path(matching_ipl_file_path.clone()),
    )
    .unwrap();
    main_window_state.last_gc_wii_diagnostics_result = Some(diagnostics_result);
    main_window_state.set_selected_gc_wii_disc_file_path(matching_disc_file_path);
    main_window_state.set_selected_gamecube_ipl_file_path(matching_ipl_file_path);

    assert_eq!(build_gc_wii_selection_trailing_text(&main_window_state), "Ready");

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_gc_wii_selection_trailing_text_reports_selected_when_the_live_selection_differs() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-selection-trailing-selected");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    main_window_state.main_window_state_file_path = None;
    main_window_state.last_gc_wii_diagnostics_result = Some(build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "gc-wii-selection-trailing-selected",
        PathBuf::from("C:/roms/Mario Galaxy.iso"),
        None,
        "C:/captures/gc-wii-selection-trailing-selected",
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    ));
    main_window_state.set_selected_gc_wii_disc_file_path(PathBuf::from("C:/roms/Wind Waker.gcm"));

    assert_eq!(build_gc_wii_selection_trailing_text(&main_window_state), "Selected");

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn launch_last_gc_wii_diagnostics_again_requires_a_successful_result() {
    let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());

    main_window_state.launch_last_gc_wii_diagnostics_again();

    assert_eq!(
        main_window_state.last_gc_wii_error_message.as_deref(),
        Some("app-desktop could not rerun the last GC/Wii diagnostics because no successful run is available yet.")
    );
    assert!(main_window_state.pending_gc_wii_diagnostics_receiver.is_none());
}

#[test]
fn poll_pending_gc_wii_direct_execution_result_records_inspection_output_without_replacing_the_last_successful_bundle() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-direct-inspection-output");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    let last_gc_wii_diagnostics_result = build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "gc-wii-direct-inspection-output",
        temporary_repository_root
            .join("game_library")
            .join("Mario Galaxy.iso"),
        None,
        &temporary_repository_root
            .join("captures")
            .join("gc-wii-direct-inspection-output")
            .display()
            .to_string(),
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    );
    let (direct_execution_sender, direct_execution_receiver) = std::sync::mpsc::channel();
    main_window_state.last_gc_wii_output_text = Some(last_gc_wii_diagnostics_result.formatted_output.clone());
    main_window_state.last_gc_wii_output_kind = Some(super::AppDesktopMainWindowGcWiiOutputKind::Diagnostics);
    main_window_state.last_gc_wii_diagnostics_result = Some(last_gc_wii_diagnostics_result.clone());
    main_window_state.pending_gc_wii_direct_execution_receiver = Some(direct_execution_receiver);
    main_window_state.pending_gc_wii_direct_execution_kind =
        Some(super::app_desktop_main_window_gc_wii_direct_execution::AppDesktopMainWindowGcWiiDirectExecutionKind::Inspection);
    direct_execution_sender
        .send(Ok(AppDesktopMainWindowGcWiiDirectExecutionResult {
            headless_output: "Dolrus headless GC/Wii disc inspection completed.".to_owned(),
            formatted_output:
                "Dolrus desktop GC/Wii direct inspection completed.\ncopy-ready-command label=headless-inspect command=cargo run -q -p app-headless -- gc-wii-disc-inspect".to_owned(),
            launch_capture_json_file_path: None,
        }))
        .unwrap();

    main_window_state.poll_pending_gc_wii_direct_execution_result(&eframe::egui::Context::default());

    assert_eq!(main_window_state.last_gc_wii_diagnostics_result, Some(last_gc_wii_diagnostics_result));
    assert!(
        main_window_state
            .last_gc_wii_output_text
            .as_deref()
            .is_some_and(|output_text| output_text.contains("Dolrus desktop GC/Wii direct inspection completed."))
    );
    assert!(
        main_window_state
            .last_gc_wii_output_text
            .as_deref()
            .is_some_and(|output_text| output_text.contains("copy-ready-command label=headless-inspect"))
    );
    assert_eq!(
        main_window_state.last_gc_wii_output_kind,
        Some(super::AppDesktopMainWindowGcWiiOutputKind::Direct(
            super::app_desktop_main_window_gc_wii_direct_execution::AppDesktopMainWindowGcWiiDirectExecutionKind::Inspection,
        ))
    );
    assert!(
        main_window_state
            .pending_gc_wii_direct_execution_receiver
            .is_none()
    );
    assert!(main_window_state.pending_gc_wii_direct_execution_kind.is_none());

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn poll_pending_gc_wii_direct_execution_result_records_boot_state_output_without_replacing_the_last_successful_bundle() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-direct-boot-state-output");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    let last_gc_wii_diagnostics_result = build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "gc-wii-direct-boot-state-output",
        temporary_repository_root
            .join("game_library")
            .join("Mario Galaxy.iso"),
        None,
        &temporary_repository_root
            .join("captures")
            .join("gc-wii-direct-boot-state-output")
            .display()
            .to_string(),
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    );
    let (direct_execution_sender, direct_execution_receiver) = std::sync::mpsc::channel();
    let direct_boot_state_artifact_file_path = temporary_repository_root
        .join("captures")
        .join("gc-wii-direct-boot-state-output")
        .join("direct-boot-state.json");
    main_window_state.last_gc_wii_output_text = Some(last_gc_wii_diagnostics_result.formatted_output.clone());
    main_window_state.last_gc_wii_output_kind = Some(super::AppDesktopMainWindowGcWiiOutputKind::Diagnostics);
    main_window_state.last_gc_wii_diagnostics_result = Some(last_gc_wii_diagnostics_result.clone());
    main_window_state.pending_gc_wii_direct_execution_receiver = Some(direct_execution_receiver);
    main_window_state.pending_gc_wii_direct_execution_kind =
        Some(super::app_desktop_main_window_gc_wii_direct_execution::AppDesktopMainWindowGcWiiDirectExecutionKind::BootState);
    direct_execution_sender
        .send(Ok(AppDesktopMainWindowGcWiiDirectExecutionResult {
            headless_output: "Dolrus headless GC/Wii disc boot-state capture completed.".to_owned(),
            formatted_output: format!(
                "Dolrus desktop GC/Wii direct boot-state capture completed.\nlaunch-capture path={}\ncopy-ready-command label=headless-boot-state command=cargo run -q -p app-headless -- gc-wii-disc-boot-state",
                direct_boot_state_artifact_file_path.display()
            ),
            launch_capture_json_file_path: Some(direct_boot_state_artifact_file_path.clone()),
        }))
        .unwrap();

    main_window_state.poll_pending_gc_wii_direct_execution_result(&eframe::egui::Context::default());

    assert_eq!(main_window_state.last_gc_wii_diagnostics_result, Some(last_gc_wii_diagnostics_result));
    assert!(
        main_window_state
            .last_gc_wii_output_text
            .as_deref()
            .is_some_and(|output_text| output_text.contains("Dolrus desktop GC/Wii direct boot-state capture completed."))
    );
    assert!(
        main_window_state
            .last_gc_wii_output_text
            .as_deref()
            .is_some_and(|output_text| output_text.contains("copy-ready-command label=headless-boot-state"))
    );
    assert!(
        main_window_state
            .last_gc_wii_output_text
            .as_deref()
            .is_some_and(|output_text| output_text.contains(&direct_boot_state_artifact_file_path.display().to_string()))
    );
    assert_eq!(
        main_window_state.last_gc_wii_output_kind,
        Some(super::AppDesktopMainWindowGcWiiOutputKind::Direct(
            super::app_desktop_main_window_gc_wii_direct_execution::AppDesktopMainWindowGcWiiDirectExecutionKind::BootState,
        ))
    );
    assert_eq!(
        main_window_state.last_gc_wii_direct_boot_state_artifact_file_path,
        Some(direct_boot_state_artifact_file_path)
    );
    assert!(
        main_window_state
            .pending_gc_wii_direct_execution_receiver
            .is_none()
    );
    assert!(main_window_state.pending_gc_wii_direct_execution_kind.is_none());

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn poll_pending_gc_wii_direct_execution_result_records_main_dol_output_without_replacing_the_last_successful_bundle() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-direct-main-dol-output");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    let last_gc_wii_diagnostics_result = build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "gc-wii-direct-main-dol-output",
        temporary_repository_root
            .join("game_library")
            .join("Mario Galaxy.iso"),
        None,
        &temporary_repository_root
            .join("captures")
            .join("gc-wii-direct-main-dol-output")
            .display()
            .to_string(),
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    );
    let (direct_execution_sender, direct_execution_receiver) = std::sync::mpsc::channel();
    let direct_main_dol_artifact_file_path = temporary_repository_root
        .join("captures")
        .join("gc-wii-direct-main-dol-output")
        .join("direct-main-dol-step.json");
    main_window_state.last_gc_wii_output_text = Some(last_gc_wii_diagnostics_result.formatted_output.clone());
    main_window_state.last_gc_wii_output_kind = Some(super::AppDesktopMainWindowGcWiiOutputKind::Diagnostics);
    main_window_state.last_gc_wii_diagnostics_result = Some(last_gc_wii_diagnostics_result.clone());
    main_window_state.pending_gc_wii_direct_execution_receiver = Some(direct_execution_receiver);
    main_window_state.pending_gc_wii_direct_execution_kind = Some(AppDesktopMainWindowGcWiiDirectExecutionKind::MainDolStep);
    direct_execution_sender
        .send(Ok(AppDesktopMainWindowGcWiiDirectExecutionResult {
            headless_output: "Dolrus headless GC/Wii disc main-DOL step completed.".to_owned(),
            formatted_output: format!(
                "Dolrus desktop GC/Wii direct main-DOL step completed.\nlaunch-capture path={}\ncopy-ready-command label=headless-main-dol-step command=cargo run -q -p app-headless -- gc-wii-disc-main-dol-step",
                direct_main_dol_artifact_file_path.display()
            ),
            launch_capture_json_file_path: Some(direct_main_dol_artifact_file_path.clone()),
        }))
        .unwrap();

    main_window_state.poll_pending_gc_wii_direct_execution_result(&eframe::egui::Context::default());

    assert_eq!(main_window_state.last_gc_wii_diagnostics_result, Some(last_gc_wii_diagnostics_result));
    assert!(
        main_window_state
            .last_gc_wii_output_text
            .as_deref()
            .is_some_and(|output_text| output_text.contains("Dolrus desktop GC/Wii direct main-DOL step completed."))
    );
    assert!(
        main_window_state
            .last_gc_wii_output_text
            .as_deref()
            .is_some_and(|output_text| output_text.contains("copy-ready-command label=headless-main-dol-step"))
    );
    assert!(
        main_window_state
            .last_gc_wii_output_text
            .as_deref()
            .is_some_and(|output_text| output_text.contains(&direct_main_dol_artifact_file_path.display().to_string()))
    );
    assert_eq!(
        main_window_state.last_gc_wii_output_kind,
        Some(super::AppDesktopMainWindowGcWiiOutputKind::Direct(
            AppDesktopMainWindowGcWiiDirectExecutionKind::MainDolStep,
        ))
    );
    assert_eq!(
        main_window_state.last_gc_wii_direct_main_dol_step_artifact_file_path,
        Some(direct_main_dol_artifact_file_path)
    );
    assert!(
        main_window_state
            .pending_gc_wii_direct_execution_receiver
            .is_none()
    );
    assert!(main_window_state.pending_gc_wii_direct_execution_kind.is_none());

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn resolve_active_staged_selection_source_falls_back_to_the_remaining_staged_source() {
    assert_eq!(
        resolve_active_staged_selection_source(Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection), false, true),
        Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles)
    );
    assert_eq!(
        resolve_active_staged_selection_source(Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles), true, false),
        Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection)
    );
}

#[test]
fn remove_selected_direct_rom_file_path_drops_only_the_targeted_pick_and_clears_copied_preview_feedback() {
    let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    main_window_state.selected_direct_rom_file_paths = vec![
        PathBuf::from("C:/Projects/Dolrus/external-roms/Golden Sun.gba"),
        PathBuf::from("C:/Projects/Dolrus/external-roms/Metroid Fusion.gba"),
    ];
    main_window_state.active_staged_selection_source = Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles);
    main_window_state.last_copied_command_label = Some("desktop-picked-files");

    main_window_state.remove_selected_direct_rom_file_path(Path::new("C:/Projects/Dolrus/external-roms/Golden Sun.gba"));

    assert_eq!(
        main_window_state.selected_direct_rom_file_paths,
        vec![PathBuf::from(
            "C:/Projects/Dolrus/external-roms/Metroid Fusion.gba"
        )]
    );
    assert_eq!(
        main_window_state.active_staged_selection_source(),
        Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles)
    );
    assert_eq!(main_window_state.last_copied_command_label, None);
}

#[test]
fn remove_selected_direct_rom_file_path_falls_back_to_repo_selection_when_no_picks_remain() {
    let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    main_window_state.selected_repo_rom_file_paths = vec![PathBuf::from(
        "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba",
    )];
    main_window_state.selected_direct_rom_file_paths = vec![PathBuf::from("C:/Projects/Dolrus/external-roms/Golden Sun.gba")];
    main_window_state.active_staged_selection_source = Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles);

    main_window_state.remove_selected_direct_rom_file_path(Path::new("C:/Projects/Dolrus/external-roms/Golden Sun.gba"));

    assert!(main_window_state.selected_direct_rom_file_paths.is_empty());
    assert_eq!(
        main_window_state.active_staged_selection_source(),
        Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection)
    );
}

#[test]
fn add_selected_repo_rom_file_path_replaces_the_current_repo_game_and_clears_copied_preview_feedback() {
    let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    main_window_state.selected_repo_rom_file_paths = vec![PathBuf::from(
        "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba",
    )];
    main_window_state.selected_direct_rom_file_paths = vec![PathBuf::from("C:/Projects/Dolrus/external-roms/Golden Sun.gba")];
    main_window_state.last_copied_command_label = Some("desktop-selection");

    main_window_state.add_selected_repo_rom_file_path(Path::new("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"));

    assert_eq!(
        main_window_state.selected_repo_rom_file_paths,
        vec![PathBuf::from(
            "C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"
        )]
    );
    assert!(main_window_state.selected_direct_rom_file_paths.is_empty());
    assert_eq!(
        main_window_state.active_staged_selection_source(),
        Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection)
    );
    assert_eq!(main_window_state.last_copied_command_label, None);
}

#[test]
fn remove_selected_repo_rom_file_path_drops_only_the_targeted_repo_selection_and_clears_copied_preview_feedback() {
    let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    main_window_state.selected_repo_rom_file_paths = vec![
        PathBuf::from("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"),
        PathBuf::from("C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"),
    ];
    main_window_state.active_staged_selection_source = Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection);
    main_window_state.last_copied_command_label = Some("desktop-selection");

    main_window_state.remove_selected_repo_rom_file_path(Path::new("C:/Projects/Dolrus/game_library/gba/Golden Sun.gba"));

    assert_eq!(
        main_window_state.selected_repo_rom_file_paths,
        vec![PathBuf::from(
            "C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba"
        )]
    );
    assert_eq!(
        main_window_state.active_staged_selection_source(),
        Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection)
    );
    assert_eq!(main_window_state.last_copied_command_label, None);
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
        .join("app-desktop-main-window-state.json");
    let browse_catalog = AppDesktopGbaBrowseCatalog {
        rom_entries: vec![AppDesktopGbaBrowseEntry {
            cartridge_rom_file_name: "Golden Sun.gba".to_owned(),
            cartridge_rom_query: "Golden Sun.gba".to_owned(),
            cartridge_rom_file_path: existing_repo_rom_file_path.clone(),
            cartridge_save_file_path: existing_repo_rom_file_path.with_extension("sav"),
            cartridge_save_file_exists: false,
            inspection: None,
            inspection_error_message: None,
        }],
        unavailable_reason: None,
    };

    fs::write(&existing_repo_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    fs::create_dir_all(&external_rom_directory).unwrap();
    fs::write(&existing_direct_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    save_persisted_main_window_state(
        &state_file_path,
        &AppDesktopMainWindowPersistedState {
            selected_repo_rom_file_paths: vec![stale_repo_rom_file_path, existing_repo_rom_file_path.clone()],
            selected_direct_rom_file_paths: vec![
                stale_direct_rom_file_path,
                existing_direct_rom_file_path.clone(),
            ],
            active_staged_selection_source: Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles),
            preferred_render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
            use_repo_gba_bios: false,
            gc_wii_diagnostics_selection: AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection::default(),
            last_successful_launch_record: None,
            last_launch_failure: None,
            last_successful_gc_wii_diagnostics_record: None,
        },
    )
    .unwrap();

    let main_window_state = AppDesktopMainWindowState::new(nested_working_directory, browse_catalog);

    assert!(main_window_state.selected_repo_rom_file_paths.is_empty());
    assert_eq!(main_window_state.selected_direct_rom_file_paths, vec![existing_direct_rom_file_path]);
    assert_eq!(
        main_window_state.active_staged_selection_source(),
        Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles)
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn set_preferred_render_output_kind_updates_launch_plan_building_and_persists_the_choice() {
    let temporary_repository_root = create_temporary_repository_layout("set-render-output-kind");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
    let rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
    let state_file_path = temporary_repository_root
        .join("dolrus")
        .join("target")
        .join("app-desktop-main-window-state.json");
    let browse_catalog = AppDesktopGbaBrowseCatalog {
        rom_entries: vec![AppDesktopGbaBrowseEntry {
            cartridge_rom_file_name: "Golden Sun.gba".to_owned(),
            cartridge_rom_query: "Golden Sun.gba".to_owned(),
            cartridge_rom_file_path: rom_file_path.clone(),
            cartridge_save_file_path: rom_file_path.with_extension("sav"),
            cartridge_save_file_exists: false,
            inspection: None,
            inspection_error_message: None,
        }],
        unavailable_reason: None,
    };

    fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

    let mut main_window_state = AppDesktopMainWindowState::new(nested_working_directory, browse_catalog);
    main_window_state.last_copied_command_label = Some("desktop-selection");
    main_window_state.set_preferred_render_output_kind(AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture);

    let launch_plan = main_window_state
        .build_launch_plan_for_selected_rom_file_paths(&[rom_file_path])
        .unwrap();
    let persisted_state = load_persisted_main_window_state(&state_file_path)
        .unwrap()
        .unwrap();

    assert_eq!(
        main_window_state.preferred_render_output_kind(),
        AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture
    );
    assert_eq!(main_window_state.last_copied_command_label, None);
    assert_eq!(launch_plan.render_output_kind(), AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture);
    assert_eq!(
        launch_plan.html_viewer_output_file_path(),
        Some(
            temporary_repository_root
                .join("captures")
                .join("app-desktop-gba-session.html")
                .as_path()
        )
    );
    assert_eq!(
        launch_plan.bitmap_output_file_path(),
        Some(
            temporary_repository_root
                .join("captures")
                .join("app-desktop-gba-session.bmp")
                .as_path()
        )
    );
    assert_eq!(
        persisted_state.preferred_render_output_kind,
        AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture
    );
    assert_eq!(main_window_state.last_error_message, None);

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn set_preferred_render_output_kind_removes_the_persisted_state_when_returning_to_the_default_mode() {
    let temporary_repository_root = create_temporary_repository_layout("reset-render-output-kind");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let state_file_path = temporary_repository_root
        .join("dolrus")
        .join("target")
        .join("app-desktop-main-window-state.json");
    let browse_catalog = AppDesktopGbaBrowseCatalog {
        rom_entries: Vec::new(),
        unavailable_reason: None,
    };

    let mut main_window_state = AppDesktopMainWindowState::new(nested_working_directory, browse_catalog);

    main_window_state.set_preferred_render_output_kind(AppDesktopGbaRenderOutputKind::HtmlViewer);
    assert!(state_file_path.is_file());

    main_window_state.set_preferred_render_output_kind(AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture);

    assert_eq!(
        main_window_state.preferred_render_output_kind(),
        AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture
    );
    assert!(!state_file_path.exists());
    assert_eq!(main_window_state.last_error_message, None);

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn set_use_repo_gba_bios_updates_launch_plan_building_and_persists_the_choice() {
    let temporary_repository_root = create_temporary_repository_layout("set-use-repo-gba-bios");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
    let rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
    let state_file_path = temporary_repository_root
        .join("dolrus")
        .join("target")
        .join("app-desktop-main-window-state.json");
    let browse_catalog = AppDesktopGbaBrowseCatalog {
        rom_entries: vec![AppDesktopGbaBrowseEntry {
            cartridge_rom_file_name: "Golden Sun.gba".to_owned(),
            cartridge_rom_query: "Golden Sun.gba".to_owned(),
            cartridge_rom_file_path: rom_file_path.clone(),
            cartridge_save_file_path: rom_file_path.with_extension("sav"),
            cartridge_save_file_exists: false,
            inspection: None,
            inspection_error_message: None,
        }],
        unavailable_reason: None,
    };

    fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

    let mut main_window_state = AppDesktopMainWindowState::new(nested_working_directory, browse_catalog);
    main_window_state.last_copied_command_label = Some("desktop-selection");
    main_window_state.set_use_repo_gba_bios(true);

    let launch_plan = main_window_state
        .build_launch_plan_for_selected_rom_file_paths(&[rom_file_path])
        .unwrap();
    let persisted_state = load_persisted_main_window_state(&state_file_path)
        .unwrap()
        .unwrap();

    assert!(main_window_state.use_repo_gba_bios());
    assert_eq!(main_window_state.last_copied_command_label, None);
    assert_eq!(
        launch_plan.console_launch_plans()[0].bios_file_path(),
        Some(
            temporary_repository_root
                .join("game_library")
                .join("gba_bios.bin")
                .as_path()
        )
    );
    assert!(persisted_state.use_repo_gba_bios);
    assert_eq!(main_window_state.last_error_message, None);

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn app_new_restores_repo_relative_gba_paths_from_the_current_repository_root() {
    let temporary_repository_root = create_temporary_repository_layout("restore-gba-stale-repo-paths");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let current_repo_rom_file_path = temporary_repository_root
        .join("game_library")
        .join("gba")
        .join("Golden Sun.gba");
    let current_bitmap_file_path = temporary_repository_root
        .join("captures")
        .join("app-desktop-gba-session.bmp");
    let state_file_path = temporary_repository_root
        .join("dolrus")
        .join("target")
        .join("app-desktop-main-window-state.json");
    let browse_catalog = AppDesktopGbaBrowseCatalog {
        rom_entries: vec![AppDesktopGbaBrowseEntry {
            cartridge_rom_file_name: "Golden Sun.gba".to_owned(),
            cartridge_rom_query: "Golden Sun.gba".to_owned(),
            cartridge_rom_file_path: current_repo_rom_file_path.clone(),
            cartridge_save_file_path: current_repo_rom_file_path.with_extension("sav"),
            cartridge_save_file_exists: false,
            inspection: None,
            inspection_error_message: None,
        }],
        unavailable_reason: None,
    };
    let persisted_launch_plan = AppDesktopGbaLaunchPlan {
        console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
            console_index: 0,
            bios_file_path: Some(PathBuf::from("X:/old-root/game_library/gba_bios.bin")),
            cartridge_rom_file_path: PathBuf::from("X:/old-root/game_library/gba/Golden Sun.gba"),
            cartridge_save_file_path: None,
            cartridge_save_output_file_path: PathBuf::from("X:/old-root/game_library/gba/Golden Sun.sav"),
        }],
        render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
        render_output_file_path: PathBuf::from("X:/old-root/captures/app-desktop-gba-session.bmp"),
        bitmap_output_file_path: None,
    };

    fs::write(&current_repo_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    fs::create_dir_all(current_bitmap_file_path.parent().unwrap()).unwrap();
    fs::write(
        &current_bitmap_file_path,
        build_test_bitmap_bytes(2, 1, false, &[[0x11, 0x22, 0x33, 0xFF], [0x44, 0x55, 0x66, 0xFF]]),
    )
    .unwrap();
    save_persisted_main_window_state(
        &state_file_path,
        &AppDesktopMainWindowPersistedState {
            selected_repo_rom_file_paths: vec![PathBuf::from("X:/old-root/game_library/gba/Golden Sun.gba")],
            selected_direct_rom_file_paths: Vec::new(),
            active_staged_selection_source: Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection),
            preferred_render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
            use_repo_gba_bios: false,
            gc_wii_diagnostics_selection: AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection::default(),
            last_successful_launch_record: Some(AppDesktopMainWindowPersistedLaunchRecord {
                launch_plan: persisted_launch_plan,
                headless_output: "Published frames: 1.".to_owned(),
                opened_html_viewer_file_path: None,
                html_viewer_open_error_message: None,
            }),
            last_launch_failure: None,
            last_successful_gc_wii_diagnostics_record: None,
        },
    )
    .unwrap();

    let main_window_state = AppDesktopMainWindowState::new(nested_working_directory, browse_catalog);
    let restored_launch_result = main_window_state.last_launch_result.as_ref().unwrap();

    assert_eq!(main_window_state.selected_repo_rom_file_paths, vec![current_repo_rom_file_path.clone()]);
    assert_eq!(
        main_window_state
            .last_attempted_launch_plan
            .as_ref()
            .unwrap()
            .console_launch_plans()[0]
            .cartridge_rom_file_path(),
        current_repo_rom_file_path.as_path()
    );
    assert_eq!(
        restored_launch_result.launch_plan.console_launch_plans()[0].cartridge_rom_file_path(),
        current_repo_rom_file_path.as_path()
    );
    assert_eq!(
        restored_launch_result
            .bitmap_capture
            .as_ref()
            .unwrap()
            .file_path(),
        current_bitmap_file_path.as_path()
    );
    assert_eq!(main_window_state.last_error_message, None);

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn refresh_browse_catalog_reloads_repo_entries_after_starting_empty() {
    let temporary_repository_root = create_repository_layout_without_gba_directory("refresh-browse-catalog-from-empty");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
    let rom_file_path = gba_game_library_directory.join("Golden Sun.gba");

    let empty_browse_catalog = load_gba_game_library_browse_catalog(&nested_working_directory).unwrap();
    assert!(empty_browse_catalog.rom_entries().is_empty());
    assert_eq!(
        empty_browse_catalog.unavailable_reason(),
        Some("The repo `game_library/gba` directory is missing. Create or restore it, then refresh the library.")
    );

    let mut main_window_state = AppDesktopMainWindowState::new(nested_working_directory.clone(), empty_browse_catalog);
    assert!(main_window_state.browse_catalog.rom_entries().is_empty());

    fs::create_dir_all(&gba_game_library_directory).unwrap();
    fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

    main_window_state.refresh_browse_catalog().unwrap();

    assert_eq!(main_window_state.browse_catalog.rom_entries().len(), 1);
    assert_eq!(main_window_state.browse_catalog.unavailable_reason(), None);
    assert_eq!(
        main_window_state.browse_catalog.rom_entries()[0].cartridge_rom_file_path(),
        rom_file_path.as_path()
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn refresh_browse_catalog_clears_a_stale_error_after_the_repo_library_recovers() {
    let temporary_repository_root = create_repository_layout_without_gba_directory("refresh-browse-catalog-clears-error");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
    let rom_file_path = gba_game_library_directory.join("Golden Sun.gba");

    let empty_browse_catalog = load_gba_game_library_browse_catalog(&nested_working_directory).unwrap();
    let mut main_window_state = AppDesktopMainWindowState::new(nested_working_directory.clone(), empty_browse_catalog);
    main_window_state.last_error_message = Some("stale error".to_owned());

    fs::create_dir_all(&gba_game_library_directory).unwrap();
    fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

    main_window_state.refresh_browse_catalog().unwrap();

    assert_eq!(main_window_state.last_error_message, None);
    assert_eq!(main_window_state.browse_catalog.rom_entries().len(), 1);

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn refresh_browse_catalog_clears_stale_copied_command_feedback_after_reloading_repo_entries() {
    let temporary_repository_root = create_temporary_repository_layout("refresh-browse-catalog-clears-copied-command");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
    let first_rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
    let second_rom_file_path = gba_game_library_directory.join("Metroid Fusion.gba");

    fs::write(&first_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

    let mut main_window_state = AppDesktopMainWindowState::new(
        nested_working_directory.clone(),
        load_gba_game_library_browse_catalog(&nested_working_directory).unwrap(),
    );
    main_window_state.last_copied_command_label = Some("desktop-selection");

    fs::write(&second_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

    main_window_state.refresh_browse_catalog().unwrap();

    assert_eq!(main_window_state.last_copied_command_label, None);
    assert_eq!(main_window_state.browse_catalog.rom_entries().len(), 2);

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn game_library_empty_state_lines_report_repo_unavailability_when_the_catalog_fell_back_to_empty() {
    let main_window_state = AppDesktopMainWindowState::new(
        PathBuf::from("C:/Projects/Dolrus/dolrus"),
        AppDesktopGbaBrowseCatalog {
            rom_entries: Vec::new(),
            unavailable_reason: Some("The repo `game_library/gba` directory is missing. Create or restore it, then refresh the library.".to_owned()),
        },
    );

    assert_eq!(
        main_window_state.game_library_empty_state_lines(),
        vec![
            "Repo GBA library is currently unavailable.".to_owned(),
            "The repo `game_library/gba` directory is missing. Create or restore it, then refresh the library.".to_owned(),
            "Use Pick ROM to open one ROM directly, then Refresh Library after the repo library is restored.".to_owned(),
        ]
    );
}

#[test]
fn game_library_empty_state_lines_keep_the_generic_message_for_a_real_empty_repo_library() {
    let main_window_state = AppDesktopMainWindowState::new(
        PathBuf::from("C:/Projects/Dolrus/dolrus"),
        AppDesktopGbaBrowseCatalog {
            rom_entries: Vec::new(),
            unavailable_reason: None,
        },
    );

    assert_eq!(
        main_window_state.game_library_empty_state_lines(),
        vec![
            "No repo GBA ROMs are currently available.".to_owned(),
            "Use Pick ROM to open one ROM outside the game library.".to_owned(),
        ]
    );
}

#[test]
fn build_persisted_state_includes_the_last_successful_launch_record() {
    let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    let mut last_launch_result = build_test_html_launch_result();
    last_launch_result.opened_html_viewer_file_path = Some(PathBuf::from("C:/Projects/Dolrus/captures/app-desktop-gba-session.html"));
    main_window_state.last_launch_result = Some(last_launch_result.clone());

    let persisted_state = main_window_state.build_persisted_state();

    assert_eq!(
        persisted_state.last_successful_launch_record,
        Some(AppDesktopMainWindowPersistedLaunchRecord {
            launch_plan: last_launch_result.launch_plan,
            headless_output: last_launch_result.headless_output,
            opened_html_viewer_file_path: last_launch_result.opened_html_viewer_file_path,
            html_viewer_open_error_message: last_launch_result.html_viewer_open_error_message,
        })
    );
}

#[test]
fn build_persisted_state_includes_the_last_launch_failure() {
    let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    let last_launch_failure = AppDesktopMainWindowLaunchFailure::new(
        "headless bridge failed",
        vec![PathBuf::from(
            "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba",
        )],
        Some(build_test_html_launch_result().launch_plan),
    );
    main_window_state.last_launch_failure = Some(last_launch_failure.clone());

    let persisted_state = main_window_state.build_persisted_state();

    assert_eq!(persisted_state.last_launch_failure, Some(last_launch_failure));
}

#[test]
fn start_launch_for_selected_rom_file_paths_persists_failures_that_happen_before_a_launch_plan_is_built() {
    let temporary_repository_root = create_temporary_repository_layout("persist-pre-plan-launch-failure");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let state_file_path = temporary_repository_root
        .join("dolrus")
        .join("target")
        .join("app-desktop-main-window-state.json");
    let mut main_window_state = AppDesktopMainWindowState::new(
        nested_working_directory,
        AppDesktopGbaBrowseCatalog {
            rom_entries: Vec::new(),
            unavailable_reason: None,
        },
    );

    main_window_state.start_launch_for_selected_rom_file_paths(vec![PathBuf::from("C:/")]);

    let persisted_state = load_persisted_main_window_state(&state_file_path)
        .unwrap()
        .unwrap();
    let expected_failure = AppDesktopMainWindowLaunchFailure::new(
        "app-desktop could not derive a GBA save output path from ROM path 'C:/' because it has no parent directory",
        vec![PathBuf::from("C:/")],
        None,
    );

    assert_eq!(main_window_state.last_launch_failure, Some(expected_failure.clone()));
    assert_eq!(persisted_state.last_launch_failure, Some(expected_failure));
    assert_eq!(
        main_window_state.last_error_message.as_deref(),
        Some("app-desktop could not derive a GBA save output path from ROM path 'C:/' because it has no parent directory")
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn start_launch_for_plan_rejects_new_gba_work_while_another_gba_launch_is_running() {
    let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    let (_launch_result_sender, launch_result_receiver) = std::sync::mpsc::channel();
    main_window_state.main_window_state_file_path = None;
    main_window_state.pending_launch_receiver = Some(launch_result_receiver);

    main_window_state.start_launch_for_plan(build_test_launch_result().launch_plan);

    assert_eq!(
        main_window_state.last_error_message.as_deref(),
        Some("A GBA launch is already running in the native main window.")
    );
    assert!(main_window_state.pending_launch_receiver.is_some());
}

#[test]
fn start_launch_for_plan_rejects_new_gba_work_while_gc_wii_background_work_is_running() {
    let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    let (_diagnostics_result_sender, diagnostics_result_receiver) = std::sync::mpsc::channel();
    main_window_state.main_window_state_file_path = None;
    main_window_state.pending_gc_wii_diagnostics_receiver = Some(diagnostics_result_receiver);

    main_window_state.start_launch_for_plan(build_test_launch_result().launch_plan);

    assert_eq!(
        main_window_state.last_error_message.as_deref(),
        Some("A background desktop task is already running.")
    );
    assert!(main_window_state.pending_launch_receiver.is_none());
    assert!(main_window_state.pending_gc_wii_diagnostics_receiver.is_some());
}

#[test]
fn build_persisted_state_includes_the_current_gc_wii_diagnostics_selection() {
    let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    main_window_state.main_window_state_file_path = None;
    main_window_state
        .gc_wii_diagnostics_selection
        .set_selected_disc_file_path(PathBuf::from("C:/roms/Mario Galaxy.iso"));
    main_window_state
        .gc_wii_diagnostics_selection
        .set_selected_gamecube_ipl_file_path(PathBuf::from("C:/roms/gc-ipl.bin"));
    main_window_state
        .gc_wii_diagnostics_selection
        .set_maximum_apploader_callback_instruction_count(144);
    main_window_state
        .gc_wii_diagnostics_selection
        .set_main_dol_instruction_count(27);
    main_window_state
        .gc_wii_diagnostics_selection
        .set_main_dol_trace_instruction_count(5);
    main_window_state
        .gc_wii_diagnostics_selection
        .set_main_dol_read_capture_limit(9);
    main_window_state
        .gc_wii_diagnostics_selection
        .set_main_dol_write_capture_limit(7);
    main_window_state
        .gc_wii_diagnostics_selection
        .enable_main_dol_capture_address_range();
    main_window_state
        .gc_wii_diagnostics_selection
        .set_main_dol_capture_address_range_start(0x8000_3204);
    main_window_state
        .gc_wii_diagnostics_selection
        .set_main_dol_capture_address_range_end_exclusive(0x8000_3214);
    main_window_state
        .gc_wii_diagnostics_selection
        .set_wii_common_key(0, [0x11; 16]);
    main_window_state
        .gc_wii_diagnostics_selection
        .set_wii_common_key(1, [0x42; 16]);

    let persisted_state = main_window_state.build_persisted_state();

    assert_eq!(
        persisted_state.gc_wii_diagnostics_selection,
        AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection {
            selected_disc_file_path: Some(PathBuf::from("C:/roms/Mario Galaxy.iso")),
            selected_gamecube_ipl_file_path: Some(PathBuf::from("C:/roms/gc-ipl.bin")),
            maximum_apploader_callback_instruction_count: 144,
            main_dol_instruction_count: 27,
            main_dol_trace_instruction_count: 5,
            main_dol_read_capture_limit: 9,
            main_dol_write_capture_limit: 7,
            main_dol_capture_address_range: Some((0x8000_3204, 0x8000_3214)),
            wii_common_keys: vec![(0, [0x11; 16]), (1, [0x42; 16])],
        }
    );
}

#[test]
fn build_persisted_state_includes_the_last_successful_gc_wii_diagnostics_record() {
    let temporary_repository_root = create_temporary_repository_layout("persist-last-gc-wii-diagnostics-record");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    let last_gc_wii_diagnostics_result = build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "persisted-result",
        PathBuf::from("C:/roms/Mario Galaxy.iso"),
        None,
        temporary_repository_root
            .join("captures")
            .join("gc-wii-persisted-result")
            .display()
            .to_string()
            .as_str(),
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    );
    main_window_state.last_gc_wii_diagnostics_result = Some(last_gc_wii_diagnostics_result.clone());

    let persisted_state = main_window_state.build_persisted_state();

    assert_eq!(
        persisted_state.last_successful_gc_wii_diagnostics_record,
        Some(AppDesktopMainWindowPersistedGcWiiDiagnosticsRecord {
            diagnostics_plan: last_gc_wii_diagnostics_result.diagnostics_plan,
            headless_output: last_gc_wii_diagnostics_result.headless_output,
        })
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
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
            bios_file_path: Some(
                temporary_repository_root
                    .join("game_library")
                    .join("gba_bios.bin"),
            ),
            cartridge_rom_file_path: rom_file_path.clone(),
            cartridge_save_file_path: None,
            cartridge_save_output_file_path: gba_game_library_directory.join("Golden Sun.sav"),
        }],
        render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
        render_output_file_path: bitmap_file_path.clone(),
        bitmap_output_file_path: None,
    };
    let state_file_path = temporary_repository_root
        .join("dolrus")
        .join("target")
        .join("app-desktop-main-window-state.json");
    let browse_catalog = AppDesktopGbaBrowseCatalog {
        rom_entries: vec![AppDesktopGbaBrowseEntry {
            cartridge_rom_file_name: "Golden Sun.gba".to_owned(),
            cartridge_rom_query: "Golden Sun.gba".to_owned(),
            cartridge_rom_file_path: rom_file_path.clone(),
            cartridge_save_file_path: rom_file_path.with_extension("sav"),
            cartridge_save_file_exists: false,
            inspection: None,
            inspection_error_message: None,
        }],
        unavailable_reason: None,
    };

    fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    fs::create_dir_all(bitmap_file_path.parent().unwrap()).unwrap();
    fs::write(
        &bitmap_file_path,
        build_test_bitmap_bytes(2, 1, true, &[[0x01, 0x02, 0x03, 0xFF], [0x04, 0x05, 0x06, 0xFF]]),
    )
    .unwrap();
    save_persisted_main_window_state(
        &state_file_path,
        &AppDesktopMainWindowPersistedState {
            selected_repo_rom_file_paths: vec![rom_file_path.clone()],
            selected_direct_rom_file_paths: Vec::new(),
            active_staged_selection_source: Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection),
            preferred_render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
            use_repo_gba_bios: false,
            gc_wii_diagnostics_selection: AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection::default(),
            last_successful_launch_record: Some(AppDesktopMainWindowPersistedLaunchRecord {
                launch_plan: expected_launch_plan.clone(),
                headless_output: "Published frames: 1.".to_owned(),
                opened_html_viewer_file_path: None,
                html_viewer_open_error_message: None,
            }),
            last_launch_failure: None,
            last_successful_gc_wii_diagnostics_record: None,
        },
    )
    .unwrap();

    let main_window_state = AppDesktopMainWindowState::new(nested_working_directory, browse_catalog);
    let restored_launch_result = main_window_state.last_launch_result.as_ref().unwrap();

    assert_eq!(main_window_state.last_attempted_launch_plan, Some(expected_launch_plan));
    assert_eq!(restored_launch_result.headless_output, "Published frames: 1.");
    assert_eq!(
        restored_launch_result
            .bitmap_capture
            .as_ref()
            .unwrap()
            .file_path(),
        bitmap_file_path.as_path()
    );
    assert_eq!(restored_launch_result.bitmap_capture.as_ref().unwrap().width(), 2);
    assert_eq!(restored_launch_result.bitmap_capture.as_ref().unwrap().height(), 1);
    assert_eq!(restored_launch_result.opened_html_viewer_file_path, None);
    assert_eq!(restored_launch_result.html_viewer_open_error_message, None);
    assert_eq!(main_window_state.last_error_message, None);

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn app_new_restores_the_last_launch_failure_from_persisted_state() {
    let temporary_repository_root = create_temporary_repository_layout("restore-last-launch-failure");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
    let rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
    let bitmap_file_path = temporary_repository_root
        .join("captures")
        .join("app-desktop-gba-session.bmp");
    let expected_launch_plan = AppDesktopGbaLaunchPlan {
        console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
            console_index: 0,
            bios_file_path: Some(
                temporary_repository_root
                    .join("game_library")
                    .join("gba_bios.bin"),
            ),
            cartridge_rom_file_path: rom_file_path.clone(),
            cartridge_save_file_path: None,
            cartridge_save_output_file_path: gba_game_library_directory.join("Golden Sun.sav"),
        }],
        render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
        render_output_file_path: bitmap_file_path.clone(),
        bitmap_output_file_path: None,
    };
    let expected_launch_failure =
        AppDesktopMainWindowLaunchFailure::new("headless bridge failed", vec![rom_file_path.clone()], Some(expected_launch_plan.clone()));
    let state_file_path = temporary_repository_root
        .join("dolrus")
        .join("target")
        .join("app-desktop-main-window-state.json");
    let browse_catalog = AppDesktopGbaBrowseCatalog {
        rom_entries: vec![AppDesktopGbaBrowseEntry {
            cartridge_rom_file_name: "Golden Sun.gba".to_owned(),
            cartridge_rom_query: "Golden Sun.gba".to_owned(),
            cartridge_rom_file_path: rom_file_path.clone(),
            cartridge_save_file_path: rom_file_path.with_extension("sav"),
            cartridge_save_file_exists: false,
            inspection: None,
            inspection_error_message: None,
        }],
        unavailable_reason: None,
    };

    fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    fs::create_dir_all(bitmap_file_path.parent().unwrap()).unwrap();
    fs::write(
        &bitmap_file_path,
        build_test_bitmap_bytes(2, 1, true, &[[0x01, 0x02, 0x03, 0xFF], [0x04, 0x05, 0x06, 0xFF]]),
    )
    .unwrap();
    save_persisted_main_window_state(
        &state_file_path,
        &AppDesktopMainWindowPersistedState {
            selected_repo_rom_file_paths: vec![rom_file_path.clone()],
            selected_direct_rom_file_paths: Vec::new(),
            active_staged_selection_source: Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection),
            preferred_render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
            use_repo_gba_bios: false,
            gc_wii_diagnostics_selection: AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection::default(),
            last_successful_launch_record: Some(AppDesktopMainWindowPersistedLaunchRecord {
                launch_plan: expected_launch_plan.clone(),
                headless_output: "Published frames: 1.".to_owned(),
                opened_html_viewer_file_path: None,
                html_viewer_open_error_message: None,
            }),
            last_launch_failure: Some(expected_launch_failure.clone()),
            last_successful_gc_wii_diagnostics_record: None,
        },
    )
    .unwrap();

    let main_window_state = AppDesktopMainWindowState::new(nested_working_directory, browse_catalog);

    assert_eq!(main_window_state.last_attempted_launch_plan, Some(expected_launch_plan.clone()));
    assert_eq!(main_window_state.last_launch_failure, Some(expected_launch_failure));
    assert_eq!(
        main_window_state
            .build_last_failed_gba_launch_plan_for_retry()
            .unwrap(),
        expected_launch_plan
    );
    assert_eq!(
        main_window_state
            .last_launch_result
            .as_ref()
            .unwrap()
            .headless_output,
        "Published frames: 1."
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn app_new_restores_persisted_html_launch_records_without_forcing_bitmap_upgrade() {
    let temporary_repository_root = create_temporary_repository_layout("restore-html-launch-result");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
    let rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
    let persisted_html_file_path = temporary_repository_root
        .join("captures")
        .join("app-desktop-gba-session.html");
    let persisted_html_launch_plan = AppDesktopGbaLaunchPlan {
        console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
            console_index: 0,
            bios_file_path: Some(
                temporary_repository_root
                    .join("game_library")
                    .join("gba_bios.bin"),
            ),
            cartridge_rom_file_path: rom_file_path.clone(),
            cartridge_save_file_path: None,
            cartridge_save_output_file_path: gba_game_library_directory.join("Golden Sun.sav"),
        }],
        render_output_kind: AppDesktopGbaRenderOutputKind::HtmlViewer,
        render_output_file_path: persisted_html_file_path,
        bitmap_output_file_path: None,
    };
    let state_file_path = temporary_repository_root
        .join("dolrus")
        .join("target")
        .join("app-desktop-main-window-state.json");
    let browse_catalog = AppDesktopGbaBrowseCatalog {
        rom_entries: vec![AppDesktopGbaBrowseEntry {
            cartridge_rom_file_name: "Golden Sun.gba".to_owned(),
            cartridge_rom_query: "Golden Sun.gba".to_owned(),
            cartridge_rom_file_path: rom_file_path.clone(),
            cartridge_save_file_path: rom_file_path.with_extension("sav"),
            cartridge_save_file_exists: false,
            inspection: None,
            inspection_error_message: None,
        }],
        unavailable_reason: None,
    };

    fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    fs::create_dir_all(temporary_repository_root.join("captures")).unwrap();
    fs::write(
        temporary_repository_root
            .join("captures")
            .join("app-desktop-gba-session.html"),
        "<html></html>",
    )
    .unwrap();
    save_persisted_main_window_state(
        &state_file_path,
        &AppDesktopMainWindowPersistedState {
            selected_repo_rom_file_paths: vec![rom_file_path.clone()],
            selected_direct_rom_file_paths: Vec::new(),
            active_staged_selection_source: Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection),
            preferred_render_output_kind: AppDesktopGbaRenderOutputKind::HtmlViewer,
            use_repo_gba_bios: false,
            gc_wii_diagnostics_selection: AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection::default(),
            last_successful_launch_record: Some(AppDesktopMainWindowPersistedLaunchRecord {
                launch_plan: persisted_html_launch_plan.clone(),
                headless_output: "Published frames: 1.".to_owned(),
                opened_html_viewer_file_path: Some(
                    temporary_repository_root
                        .join("captures")
                        .join("app-desktop-gba-session.html"),
                ),
                html_viewer_open_error_message: None,
            }),
            last_launch_failure: None,
            last_successful_gc_wii_diagnostics_record: None,
        },
    )
    .unwrap();

    let main_window_state = AppDesktopMainWindowState::new(nested_working_directory, browse_catalog);
    let restored_launch_result = main_window_state.last_launch_result.as_ref().unwrap();

    assert_eq!(main_window_state.last_attempted_launch_plan, Some(restored_launch_result.launch_plan.clone()));
    assert_eq!(
        restored_launch_result.launch_plan.render_output_kind(),
        AppDesktopGbaRenderOutputKind::HtmlViewer
    );
    assert_eq!(restored_launch_result.bitmap_capture, None);
    assert_eq!(
        restored_launch_result.opened_html_viewer_file_path,
        Some(
            temporary_repository_root
                .join("captures")
                .join("app-desktop-gba-session.html")
        )
    );
    assert_eq!(restored_launch_result.html_viewer_open_error_message, None);
    assert_eq!(main_window_state.last_error_message, None);

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn app_new_restores_persisted_combined_launch_records_with_browser_open_failures() {
    let temporary_repository_root = create_temporary_repository_layout("restore-combined-launch-browser-failure");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
    let rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
    let html_file_path = temporary_repository_root
        .join("captures")
        .join("app-desktop-gba-session.html");
    let bitmap_file_path = temporary_repository_root
        .join("captures")
        .join("app-desktop-gba-session.bmp");
    let persisted_launch_plan = AppDesktopGbaLaunchPlan {
        console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
            console_index: 0,
            bios_file_path: Some(
                temporary_repository_root
                    .join("game_library")
                    .join("gba_bios.bin"),
            ),
            cartridge_rom_file_path: rom_file_path.clone(),
            cartridge_save_file_path: None,
            cartridge_save_output_file_path: gba_game_library_directory.join("Golden Sun.sav"),
        }],
        render_output_kind: AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture,
        render_output_file_path: html_file_path.clone(),
        bitmap_output_file_path: Some(bitmap_file_path.clone()),
    };
    let state_file_path = temporary_repository_root
        .join("dolrus")
        .join("target")
        .join("app-desktop-main-window-state.json");
    let browse_catalog = AppDesktopGbaBrowseCatalog {
        rom_entries: vec![AppDesktopGbaBrowseEntry {
            cartridge_rom_file_name: "Golden Sun.gba".to_owned(),
            cartridge_rom_query: "Golden Sun.gba".to_owned(),
            cartridge_rom_file_path: rom_file_path.clone(),
            cartridge_save_file_path: rom_file_path.with_extension("sav"),
            cartridge_save_file_exists: false,
            inspection: None,
            inspection_error_message: None,
        }],
        unavailable_reason: None,
    };

    fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    fs::create_dir_all(bitmap_file_path.parent().unwrap()).unwrap();
    fs::write(&html_file_path, "<html></html>").unwrap();
    fs::write(
        &bitmap_file_path,
        build_test_bitmap_bytes(2, 1, true, &[[0x01, 0x02, 0x03, 0xFF], [0x04, 0x05, 0x06, 0xFF]]),
    )
    .unwrap();
    save_persisted_main_window_state(
        &state_file_path,
        &AppDesktopMainWindowPersistedState {
            selected_repo_rom_file_paths: vec![rom_file_path.clone()],
            selected_direct_rom_file_paths: Vec::new(),
            active_staged_selection_source: Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection),
            preferred_render_output_kind: AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture,
            use_repo_gba_bios: false,
            gc_wii_diagnostics_selection: AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection::default(),
            last_successful_launch_record: Some(AppDesktopMainWindowPersistedLaunchRecord {
                launch_plan: persisted_launch_plan,
                headless_output: "Published frames: 1.".to_owned(),
                opened_html_viewer_file_path: None,
                html_viewer_open_error_message: Some("browser unavailable".to_owned()),
            }),
            last_launch_failure: None,
            last_successful_gc_wii_diagnostics_record: None,
        },
    )
    .unwrap();

    let main_window_state = AppDesktopMainWindowState::new(nested_working_directory, browse_catalog);
    let restored_launch_result = main_window_state.last_launch_result.as_ref().unwrap();

    assert_eq!(
        restored_launch_result
            .bitmap_capture
            .as_ref()
            .unwrap()
            .file_path(),
        bitmap_file_path.as_path()
    );
    assert_eq!(restored_launch_result.opened_html_viewer_file_path, None);
    assert_eq!(restored_launch_result.html_viewer_open_error_message.as_deref(), Some("browser unavailable"));
    assert!(build_launch_result_summary_lines(restored_launch_result).contains(&"Browser open failed: browser unavailable".to_owned()));
    assert_eq!(main_window_state.last_error_message, None);

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn app_new_restores_persisted_gc_wii_selection_and_drops_stale_ipl_paths() {
    let temporary_repository_root = create_temporary_repository_layout("restore-gc-wii-selection");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let existing_disc_file_path = temporary_repository_root.join("discs").join("Mario Galaxy.iso");
    let stale_ipl_file_path = temporary_repository_root
        .join("bios")
        .join("missing-gc-ipl.bin");
    let state_file_path = temporary_repository_root
        .join("dolrus")
        .join("target")
        .join("app-desktop-main-window-state.json");

    fs::create_dir_all(existing_disc_file_path.parent().unwrap()).unwrap();
    fs::write(&existing_disc_file_path, [0x00; 32]).unwrap();
    save_persisted_main_window_state(
        &state_file_path,
        &AppDesktopMainWindowPersistedState {
            selected_repo_rom_file_paths: Vec::new(),
            selected_direct_rom_file_paths: Vec::new(),
            active_staged_selection_source: None,
            preferred_render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
            use_repo_gba_bios: false,
            gc_wii_diagnostics_selection: AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection {
                selected_disc_file_path: Some(existing_disc_file_path.clone()),
                selected_gamecube_ipl_file_path: Some(stale_ipl_file_path),
                maximum_apploader_callback_instruction_count: 144,
                main_dol_instruction_count: 27,
                main_dol_trace_instruction_count: 5,
                main_dol_read_capture_limit: 9,
                main_dol_write_capture_limit: 7,
                main_dol_capture_address_range: Some((0x8000_3204, 0x8000_3214)),
                wii_common_keys: vec![(0, [0x11; 16]), (1, [0x42; 16])],
            },
            last_successful_launch_record: None,
            last_launch_failure: None,
            last_successful_gc_wii_diagnostics_record: None,
        },
    )
    .unwrap();

    let main_window_state = AppDesktopMainWindowState::new(nested_working_directory, build_test_browse_catalog());
    let diagnostics_options = main_window_state
        .build_current_gc_wii_diagnostics_options()
        .unwrap();

    assert_eq!(diagnostics_options.disc_file_path(), existing_disc_file_path.as_path());
    assert_eq!(diagnostics_options.gamecube_ipl_file_path(), None);
    assert_eq!(diagnostics_options.maximum_apploader_callback_instruction_count(), 144);
    assert_eq!(diagnostics_options.main_dol_instruction_count(), 27);
    assert_eq!(diagnostics_options.main_dol_trace_instruction_count(), 5);
    assert_eq!(diagnostics_options.main_dol_read_capture_limit(), 9);
    assert_eq!(diagnostics_options.main_dol_write_capture_limit(), 7);
    assert_eq!(diagnostics_options.main_dol_capture_address_range(), Some((0x8000_3204, 0x8000_3214)));
    assert_eq!(diagnostics_options.wii_common_keys(), &[(0, [0x11; 16]), (1, [0x42; 16])]);

    let reloaded_persisted_state = load_persisted_main_window_state(&state_file_path)
        .unwrap()
        .unwrap();
    assert_eq!(
        reloaded_persisted_state
            .gc_wii_diagnostics_selection
            .selected_gamecube_ipl_file_path,
        None
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn app_new_restores_persisted_gc_wii_selection_from_repo_relative_stale_paths() {
    let temporary_repository_root = create_temporary_repository_layout("restore-gc-wii-selection-stale-repo-paths");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let recovered_disc_file_path = temporary_repository_root.join("discs").join("Mario Galaxy.iso");
    let recovered_ipl_file_path = temporary_repository_root.join("bios").join("gc-ipl.bin");
    let state_file_path = temporary_repository_root
        .join("dolrus")
        .join("target")
        .join("app-desktop-main-window-state.json");

    fs::create_dir_all(recovered_disc_file_path.parent().unwrap()).unwrap();
    fs::create_dir_all(recovered_ipl_file_path.parent().unwrap()).unwrap();
    fs::write(&recovered_disc_file_path, [0x00; 32]).unwrap();
    fs::write(&recovered_ipl_file_path, [0x11; 32]).unwrap();
    save_persisted_main_window_state(
        &state_file_path,
        &AppDesktopMainWindowPersistedState {
            selected_repo_rom_file_paths: Vec::new(),
            selected_direct_rom_file_paths: Vec::new(),
            active_staged_selection_source: None,
            preferred_render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
            use_repo_gba_bios: false,
            gc_wii_diagnostics_selection: AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection {
                selected_disc_file_path: Some(PathBuf::from("X:/old-root/discs/Mario Galaxy.iso")),
                selected_gamecube_ipl_file_path: Some(PathBuf::from("X:/old-root/bios/gc-ipl.bin")),
                maximum_apploader_callback_instruction_count: 144,
                main_dol_instruction_count: 27,
                main_dol_trace_instruction_count: 5,
                main_dol_read_capture_limit: 9,
                main_dol_write_capture_limit: 7,
                main_dol_capture_address_range: Some((0x8000_3204, 0x8000_3214)),
                wii_common_keys: vec![(1, [0x42; 16])],
            },
            last_successful_launch_record: None,
            last_launch_failure: None,
            last_successful_gc_wii_diagnostics_record: None,
        },
    )
    .unwrap();

    let main_window_state = AppDesktopMainWindowState::new(nested_working_directory, build_test_browse_catalog());
    let diagnostics_options = main_window_state
        .build_current_gc_wii_diagnostics_options()
        .unwrap();

    assert_eq!(diagnostics_options.disc_file_path(), recovered_disc_file_path.as_path());
    assert_eq!(diagnostics_options.gamecube_ipl_file_path(), Some(recovered_ipl_file_path.as_path()));
    assert_eq!(diagnostics_options.maximum_apploader_callback_instruction_count(), 144);
    assert_eq!(diagnostics_options.main_dol_instruction_count(), 27);
    assert_eq!(diagnostics_options.main_dol_trace_instruction_count(), 5);
    assert_eq!(diagnostics_options.main_dol_read_capture_limit(), 9);
    assert_eq!(diagnostics_options.main_dol_write_capture_limit(), 7);
    assert_eq!(diagnostics_options.main_dol_capture_address_range(), Some((0x8000_3204, 0x8000_3214)));
    assert_eq!(diagnostics_options.wii_common_keys(), &[(1, [0x42; 16])]);
    assert_eq!(main_window_state.last_gc_wii_error_message, None);

    let reloaded_persisted_state = load_persisted_main_window_state(&state_file_path)
        .unwrap()
        .unwrap();
    assert_eq!(
        reloaded_persisted_state
            .gc_wii_diagnostics_selection
            .selected_disc_file_path,
        Some(recovered_disc_file_path)
    );
    assert_eq!(
        reloaded_persisted_state
            .gc_wii_diagnostics_selection
            .selected_gamecube_ipl_file_path,
        Some(recovered_ipl_file_path)
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn app_new_restores_the_last_successful_gc_wii_diagnostics_result_from_persisted_state() {
    let temporary_repository_root = create_temporary_repository_layout("restore-last-gc-wii-diagnostics-result");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let existing_disc_file_path = temporary_repository_root.join("discs").join("Mario Galaxy.iso");
    let diagnostics_directory_path = create_gc_wii_diagnostics_bundle_directory(&temporary_repository_root, "restore-last-result");
    let state_file_path = temporary_repository_root
        .join("dolrus")
        .join("target")
        .join("app-desktop-main-window-state.json");

    fs::create_dir_all(existing_disc_file_path.parent().unwrap()).unwrap();
    fs::write(&existing_disc_file_path, [0x00; 32]).unwrap();
    let persisted_gc_wii_diagnostics_result = build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "restore-last-result",
        existing_disc_file_path.clone(),
        None,
        &diagnostics_directory_path.display().to_string(),
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    );
    save_persisted_main_window_state(
        &state_file_path,
        &AppDesktopMainWindowPersistedState {
            selected_repo_rom_file_paths: Vec::new(),
            selected_direct_rom_file_paths: Vec::new(),
            active_staged_selection_source: None,
            preferred_render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
            use_repo_gba_bios: false,
            gc_wii_diagnostics_selection: AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection {
                selected_disc_file_path: Some(existing_disc_file_path),
                ..AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection::default()
            },
            last_successful_launch_record: None,
            last_launch_failure: None,
            last_successful_gc_wii_diagnostics_record: Some(AppDesktopMainWindowPersistedGcWiiDiagnosticsRecord {
                diagnostics_plan: persisted_gc_wii_diagnostics_result.diagnostics_plan.clone(),
                headless_output: persisted_gc_wii_diagnostics_result.headless_output.clone(),
            }),
        },
    )
    .unwrap();

    let main_window_state = AppDesktopMainWindowState::new(nested_working_directory, build_test_browse_catalog());
    let restored_gc_wii_diagnostics_result = main_window_state
        .last_gc_wii_diagnostics_result
        .as_ref()
        .unwrap();

    assert_eq!(
        restored_gc_wii_diagnostics_result.diagnostics_plan,
        persisted_gc_wii_diagnostics_result.diagnostics_plan
    );
    assert_eq!(
        restored_gc_wii_diagnostics_result
            .diagnostics_summary
            .console_name(),
        "Wii"
    );
    assert_eq!(restored_gc_wii_diagnostics_result.diagnostics_summary.disc_id(), "RMGE01");
    assert_eq!(
        restored_gc_wii_diagnostics_result.headless_output,
        "Dolrus headless GC/Wii disc diagnostics bundle completed."
    );
    assert!(
        restored_gc_wii_diagnostics_result
            .formatted_output
            .contains("Mario Galaxy")
    );
    assert_eq!(main_window_state.last_gc_wii_error_message, None);

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn app_new_restores_the_last_successful_gc_wii_diagnostics_result_from_repo_relative_stale_media_paths() {
    let temporary_repository_root = create_temporary_repository_layout("restore-last-gc-wii-diagnostics-result-stale-media");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let recovered_disc_file_path = temporary_repository_root.join("discs").join("Mario Galaxy.iso");
    let recovered_gamecube_ipl_file_path = temporary_repository_root.join("bios").join("gc-ipl.bin");
    let diagnostics_directory_path = create_gc_wii_diagnostics_bundle_directory(&temporary_repository_root, "restore-last-result-stale-media");
    let state_file_path = temporary_repository_root
        .join("dolrus")
        .join("target")
        .join("app-desktop-main-window-state.json");
    let stale_disc_file_path = PathBuf::from("X:/old-root/discs/Mario Galaxy.iso");
    let stale_gamecube_ipl_file_path = PathBuf::from("X:/old-root/bios/gc-ipl.bin");

    fs::create_dir_all(recovered_disc_file_path.parent().unwrap()).unwrap();
    fs::create_dir_all(recovered_gamecube_ipl_file_path.parent().unwrap()).unwrap();
    fs::write(&recovered_disc_file_path, [0x00; 32]).unwrap();
    fs::write(&recovered_gamecube_ipl_file_path, [0x11; 32]).unwrap();
    let persisted_gc_wii_diagnostics_result = build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "restore-last-result-stale-media",
        stale_disc_file_path.clone(),
        Some(stale_gamecube_ipl_file_path.clone()),
        &diagnostics_directory_path.display().to_string(),
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    );
    save_persisted_main_window_state(
        &state_file_path,
        &AppDesktopMainWindowPersistedState {
            selected_repo_rom_file_paths: Vec::new(),
            selected_direct_rom_file_paths: Vec::new(),
            active_staged_selection_source: None,
            preferred_render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
            use_repo_gba_bios: false,
            gc_wii_diagnostics_selection: AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection {
                selected_disc_file_path: Some(stale_disc_file_path),
                selected_gamecube_ipl_file_path: Some(stale_gamecube_ipl_file_path),
                ..AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection::default()
            },
            last_successful_launch_record: None,
            last_launch_failure: None,
            last_successful_gc_wii_diagnostics_record: Some(AppDesktopMainWindowPersistedGcWiiDiagnosticsRecord {
                diagnostics_plan: persisted_gc_wii_diagnostics_result.diagnostics_plan.clone(),
                headless_output: persisted_gc_wii_diagnostics_result.headless_output.clone(),
            }),
        },
    )
    .unwrap();

    let main_window_state = AppDesktopMainWindowState::new(nested_working_directory, build_test_browse_catalog());
    let restored_gc_wii_diagnostics_result = main_window_state
        .last_gc_wii_diagnostics_result
        .as_ref()
        .unwrap();

    assert_eq!(
        restored_gc_wii_diagnostics_result
            .diagnostics_plan
            .disc_file_path(),
        recovered_disc_file_path.as_path()
    );
    assert_eq!(
        restored_gc_wii_diagnostics_result
            .diagnostics_plan
            .gamecube_ipl_file_path(),
        Some(recovered_gamecube_ipl_file_path.as_path())
    );
    let rerun_plan = main_window_state
        .build_last_gc_wii_diagnostics_plan_for_rerun()
        .unwrap();
    let recovered_selection = main_window_state
        .build_current_gc_wii_diagnostics_options()
        .unwrap();
    assert_eq!(rerun_plan.disc_file_path(), recovered_disc_file_path.as_path());
    assert_eq!(rerun_plan.gamecube_ipl_file_path(), Some(recovered_gamecube_ipl_file_path.as_path()));
    assert_eq!(recovered_selection.disc_file_path(), recovered_disc_file_path.as_path());
    assert_eq!(recovered_selection.gamecube_ipl_file_path(), Some(recovered_gamecube_ipl_file_path.as_path()));
    assert_eq!(main_window_state.last_gc_wii_error_message, None);
    assert!(
        main_window_state
            .last_gc_wii_output_text
            .as_deref()
            .is_some_and(|output_text| output_text.contains("Dolrus desktop GC/Wii diagnostics completed."))
    );
    assert_eq!(
        main_window_state.last_gc_wii_output_kind,
        Some(super::AppDesktopMainWindowGcWiiOutputKind::Diagnostics)
    );

    let reloaded_persisted_state = load_persisted_main_window_state(&state_file_path)
        .unwrap()
        .unwrap();
    let reloaded_gc_wii_diagnostics_record = reloaded_persisted_state
        .last_successful_gc_wii_diagnostics_record
        .unwrap();
    assert_eq!(
        reloaded_gc_wii_diagnostics_record
            .diagnostics_plan
            .disc_file_path(),
        recovered_disc_file_path.as_path()
    );
    assert_eq!(
        reloaded_gc_wii_diagnostics_record
            .diagnostics_plan
            .gamecube_ipl_file_path(),
        Some(recovered_gamecube_ipl_file_path.as_path())
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn app_new_drops_a_persisted_gc_wii_diagnostics_record_when_the_bundle_is_missing() {
    let temporary_repository_root = create_temporary_repository_layout("restore-missing-gc-wii-diagnostics-result");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let existing_disc_file_path = temporary_repository_root.join("discs").join("Mario Galaxy.iso");
    let diagnostics_directory_path = temporary_repository_root
        .join("captures")
        .join("missing-gc-wii-result");
    let state_file_path = temporary_repository_root
        .join("dolrus")
        .join("target")
        .join("app-desktop-main-window-state.json");
    let persisted_gc_wii_diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
        &nested_working_directory,
        &AppDesktopGcWiiDiscDiagnosticsOptions::new(existing_disc_file_path.clone()).with_diagnostics_directory_path(diagnostics_directory_path),
    )
    .unwrap();

    fs::create_dir_all(existing_disc_file_path.parent().unwrap()).unwrap();
    fs::write(&existing_disc_file_path, [0x00; 32]).unwrap();
    save_persisted_main_window_state(
        &state_file_path,
        &AppDesktopMainWindowPersistedState {
            selected_repo_rom_file_paths: Vec::new(),
            selected_direct_rom_file_paths: Vec::new(),
            active_staged_selection_source: None,
            preferred_render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
            use_repo_gba_bios: false,
            gc_wii_diagnostics_selection: AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection {
                selected_disc_file_path: Some(existing_disc_file_path),
                ..AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection::default()
            },
            last_successful_launch_record: None,
            last_launch_failure: None,
            last_successful_gc_wii_diagnostics_record: Some(AppDesktopMainWindowPersistedGcWiiDiagnosticsRecord {
                diagnostics_plan: persisted_gc_wii_diagnostics_plan,
                headless_output: "Dolrus headless GC/Wii disc diagnostics bundle completed.".to_owned(),
            }),
        },
    )
    .unwrap();

    let main_window_state = AppDesktopMainWindowState::new(nested_working_directory, build_test_browse_catalog());
    let reloaded_persisted_state = load_persisted_main_window_state(&state_file_path)
        .unwrap()
        .unwrap();

    assert!(main_window_state.last_gc_wii_diagnostics_result.is_none());
    assert!(
        main_window_state
            .last_gc_wii_error_message
            .as_deref()
            .unwrap()
            .contains("could not restore the last successful GC/Wii diagnostics run")
    );
    assert!(
        reloaded_persisted_state
            .last_successful_gc_wii_diagnostics_record
            .is_none()
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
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
            Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection),
            &selected_repo_rom_file_paths,
            &selected_direct_rom_file_paths,
        ),
        Some(selected_repo_rom_file_paths.clone())
    );
    assert_eq!(
        build_active_staged_selection_rom_file_paths(
            Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles),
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
        build_active_command_preview_section_heading(AppDesktopMainWindowStagedSelectionSource::RepoSelection),
        "Game Library"
    );
    assert_eq!(
        build_active_command_preview_commands_heading(AppDesktopMainWindowStagedSelectionSource::PickedFiles),
        "Commands"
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
        Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles),
        Path::new("C:/Projects/Dolrus/dolrus"),
        &browse_catalog,
        &selected_repo_rom_file_paths,
        &selected_direct_rom_file_paths,
        AppDesktopGbaRenderOutputKind::BitmapCapture,
    )
    .unwrap();

    assert_eq!(active_command_preview.selection_summary_lines[0], "Picked Files: 1 game.");
    assert!(active_command_preview.selection_summary_lines[1].contains("C:/Projects/Dolrus/external-roms/Golden Sun.gba"));
    assert_eq!(active_command_preview.command_lines.len(), 3);
    assert_eq!(active_command_preview.command_lines[0].label, "desktop-picked-files");
    assert_eq!(active_command_preview.command_lines[1].label, "headless-picked-files");
    assert_eq!(active_command_preview.command_lines[2].label, "headless-inspect");
    assert!(
        active_command_preview.command_lines[2]
            .command_line
            .contains("cargo run -q -p app-headless -- gba-cartridge-inspect --cartridge-rom-file")
    );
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

    let command_preview = build_selected_repo_command_preview(
        &nested_working_directory,
        &browse_catalog,
        &selected_repo_rom_file_paths,
        AppDesktopGbaRenderOutputKind::BitmapCapture,
    );

    assert_eq!(
        command_preview.selection_summary_lines,
        vec![
            "Game Library Selection: 2 games.".to_owned(),
            second_rom_file_path.display().to_string(),
            first_rom_file_path.display().to_string(),
            format!(
                "Render output (bitmap): {}",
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
        format!(
            "cargo run -q -p app-desktop -- --open-gba-rom-file \"{}\" --open-gba-rom-file \"{}\" --render-bitmap-file {}",
            temporary_repository_root
                .join("game_library")
                .join("gba")
                .join("Metroid Fusion.gba")
                .display(),
            temporary_repository_root
                .join("game_library")
                .join("gba")
                .join("Golden Sun.gba")
                .display(),
            temporary_repository_root
                .join("captures")
                .join("app-desktop-gba-session.bmp")
                .display(),
        )
    );
    assert_eq!(command_preview.command_lines[1].label, "headless-selection");
    assert!(
        command_preview.command_lines[1]
            .command_line
            .contains("cargo run -q -p app-headless -- gba-linked-run --gba-count 2")
    );
    assert!(
        command_preview.command_lines[1]
            .command_line
            .contains("--visible-frame-publications 1")
    );
    assert!(command_preview.preview_message.is_none());

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_selected_repo_command_preview_keeps_skip_bios_headless_preview_available_without_a_repo_root() {
    let browse_catalog = build_test_browse_catalog();
    let selected_repo_rom_file_paths = vec![PathBuf::from(
        "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba",
    )];
    let isolated_working_directory = std::env::temp_dir().join("dolrus-app-desktop-selection-preview-missing-root");
    let expected_bitmap_file_path = isolated_working_directory
        .join("captures")
        .join("app-desktop-gba-session.bmp");

    let command_preview = build_selected_repo_command_preview(
        &isolated_working_directory,
        &browse_catalog,
        &selected_repo_rom_file_paths,
        AppDesktopGbaRenderOutputKind::BitmapCapture,
    );

    assert_eq!(
        command_preview.selection_summary_lines,
        vec![
            "Game Library Selection: 1 game.".to_owned(),
            "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba".to_owned(),
            format!("Render output (bitmap): {}", expected_bitmap_file_path.display()),
        ]
    );
    assert_eq!(command_preview.command_lines.len(), 3);
    assert_eq!(command_preview.command_lines[0].label, "desktop-selection");
    assert_eq!(
        command_preview.command_lines[0].command_line,
        format!(
            "cargo run -q -p app-desktop -- --open-gba-rom-file \"C:/Projects/Dolrus/game_library/gba/Golden Sun.gba\" --render-bitmap-file {}",
            expected_bitmap_file_path.display()
        )
    );
    assert_eq!(command_preview.command_lines[1].label, "headless-selection");
    assert!(
        command_preview.command_lines[1]
            .command_line
            .contains("cargo run -q -p app-headless -- gba-linked-run --gba-count 1")
    );
    assert!(
        command_preview.command_lines[1]
            .command_line
            .contains("--visible-frame-publications 1")
    );
    assert!(
        command_preview.command_lines[1]
            .command_line
            .contains(&format!("--render-bitmap-file {}", expected_bitmap_file_path.display()))
    );
    assert!(
        !command_preview.command_lines[1]
            .command_line
            .contains("--bios-file")
    );
    assert_eq!(command_preview.command_lines[2].label, "headless-inspect");
    assert_eq!(
        command_preview.command_lines[2].command_line,
        "cargo run -q -p app-headless -- gba-cartridge-inspect --game-library-gba-rom \"Golden Sun.gba\""
    );
    assert!(command_preview.preview_message.is_none());
}

#[test]
fn build_selected_repo_command_preview_uses_repo_relative_queries_for_nested_entries() {
    let temporary_repository_root = create_temporary_repository_layout("repo-command-preview-nested-queries");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let first_rom_file_path = temporary_repository_root
        .join("game_library")
        .join("gba")
        .join("RPG")
        .join("Camelot")
        .join("Golden Sun.gba");
    let second_rom_file_path = temporary_repository_root
        .join("game_library")
        .join("gba")
        .join("Metroid")
        .join("Metroid Fusion.gba");

    fs::create_dir_all(first_rom_file_path.parent().unwrap()).unwrap();
    fs::create_dir_all(second_rom_file_path.parent().unwrap()).unwrap();
    fs::write(&first_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    fs::write(&second_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

    let browse_catalog = build_test_browse_catalog_from_paths(&first_rom_file_path, &second_rom_file_path);
    let selected_repo_rom_file_paths = vec![second_rom_file_path, first_rom_file_path];

    let command_preview = build_selected_repo_command_preview(
        &nested_working_directory,
        &browse_catalog,
        &selected_repo_rom_file_paths,
        AppDesktopGbaRenderOutputKind::BitmapCapture,
    );

    assert_eq!(
        command_preview.command_lines[0].command_line,
        format!(
            "cargo run -q -p app-desktop -- --open-gba-rom-file \"{}\" --open-gba-rom-file \"{}\" --render-bitmap-file {}",
            temporary_repository_root
                .join("game_library")
                .join("gba")
                .join("Metroid")
                .join("Metroid Fusion.gba")
                .display(),
            temporary_repository_root
                .join("game_library")
                .join("gba")
                .join("RPG")
                .join("Camelot")
                .join("Golden Sun.gba")
                .display(),
            temporary_repository_root
                .join("captures")
                .join("app-desktop-gba-session.bmp")
                .display(),
        )
    );
    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_selected_repo_command_preview_includes_repo_save_inspection_for_single_saved_selection() {
    let browse_catalog = build_test_browse_catalog();
    let selected_repo_rom_file_paths = vec![PathBuf::from(
        "C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba",
    )];

    let command_preview = build_selected_repo_command_preview(
        Path::new("C:/Projects/Dolrus/dolrus"),
        &browse_catalog,
        &selected_repo_rom_file_paths,
        AppDesktopGbaRenderOutputKind::BitmapCapture,
    );

    assert_eq!(command_preview.command_lines.len(), 3);
    assert_eq!(command_preview.command_lines[2].label, "headless-inspect");
    assert_eq!(
        command_preview.command_lines[2].command_line,
        "cargo run -q -p app-headless -- gba-cartridge-inspect --game-library-gba-rom \"Metroid Fusion.gba\" --game-library-gba-save"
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

    let command_preview = build_selected_direct_rom_file_command_preview(
        &nested_working_directory,
        &[first_rom_file_path.clone(), second_rom_file_path.clone()],
        AppDesktopGbaRenderOutputKind::BitmapCapture,
    );

    assert_eq!(
        command_preview.selection_summary_lines,
        vec![
            "Picked Files: 2 games.".to_owned(),
            first_rom_file_path.display().to_string(),
            second_rom_file_path.display().to_string(),
            format!(
                "Render output (bitmap): {}",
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
            "cargo run -q -p app-desktop -- --open-gba-rom-file \"{}\" --open-gba-rom-file \"{}\" --render-bitmap-file {}",
            first_rom_file_path.display(),
            second_rom_file_path.display(),
            temporary_repository_root
                .join("captures")
                .join("app-desktop-gba-session.bmp")
                .display(),
        )
    );
    assert_eq!(command_preview.command_lines[1].label, "headless-picked-files");
    assert!(
        command_preview.command_lines[1]
            .command_line
            .contains("cargo run -q -p app-headless -- gba-linked-run --gba-count 2")
    );
    assert!(
        command_preview.command_lines[1]
            .command_line
            .contains("--visible-frame-publications 1")
    );
    assert!(command_preview.preview_message.is_none());

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_selected_direct_rom_file_command_preview_includes_existing_sibling_save_in_inspection_command() {
    let temporary_repository_root = create_temporary_repository_layout("direct-inspection-save-preview");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let external_rom_directory = temporary_repository_root.join("external-roms");
    let rom_file_path = external_rom_directory.join("Mario & Luigi.gba");
    let save_file_path = external_rom_directory.join("Mario & Luigi.sav");

    fs::create_dir_all(&external_rom_directory).unwrap();
    fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    fs::write(&save_file_path, [0x5A; 16]).unwrap();

    let command_preview = build_selected_direct_rom_file_command_preview(
        &nested_working_directory,
        std::slice::from_ref(&rom_file_path),
        AppDesktopGbaRenderOutputKind::BitmapCapture,
    );

    assert_eq!(command_preview.command_lines.len(), 3);
    assert_eq!(command_preview.command_lines[2].label, "headless-inspect");
    assert_eq!(
        command_preview.command_lines[2].command_line,
        format!(
            "cargo run -q -p app-headless -- gba-cartridge-inspect --cartridge-rom-file \"{}\" --cartridge-save-file \"{}\"",
            rom_file_path.display(),
            save_file_path.display()
        )
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_selected_direct_rom_file_command_preview_keeps_skip_bios_headless_preview_available_without_a_repo_root() {
    let selected_direct_rom_file_paths = vec![PathBuf::from("C:/Projects/Dolrus/external-roms/Golden Sun.gba")];
    let isolated_working_directory = std::env::temp_dir().join("dolrus-app-desktop-direct-preview-missing-root");
    let expected_bitmap_file_path = isolated_working_directory
        .join("captures")
        .join("app-desktop-gba-session.bmp");

    let command_preview = build_selected_direct_rom_file_command_preview(
        &isolated_working_directory,
        &selected_direct_rom_file_paths,
        AppDesktopGbaRenderOutputKind::BitmapCapture,
    );

    assert_eq!(
        command_preview.selection_summary_lines,
        vec![
            "Picked Files: 1 game.".to_owned(),
            "C:/Projects/Dolrus/external-roms/Golden Sun.gba".to_owned(),
            format!("Render output (bitmap): {}", expected_bitmap_file_path.display()),
        ]
    );
    assert_eq!(command_preview.command_lines.len(), 3);
    assert_eq!(command_preview.command_lines[0].label, "desktop-picked-files");
    assert_eq!(
        command_preview.command_lines[0].command_line,
        format!(
            "cargo run -q -p app-desktop -- --open-gba-rom-file \"C:/Projects/Dolrus/external-roms/Golden Sun.gba\" --render-bitmap-file {}",
            expected_bitmap_file_path.display()
        )
    );
    assert_eq!(command_preview.command_lines[1].label, "headless-picked-files");
    assert!(
        command_preview.command_lines[1]
            .command_line
            .contains("cargo run -q -p app-headless -- gba-linked-run --gba-count 1")
    );
    assert!(
        command_preview.command_lines[1]
            .command_line
            .contains("--visible-frame-publications 1")
    );
    assert!(
        command_preview.command_lines[1]
            .command_line
            .contains(&format!("--render-bitmap-file {}", expected_bitmap_file_path.display()))
    );
    assert!(
        !command_preview.command_lines[1]
            .command_line
            .contains("--bios-file")
    );
    assert_eq!(command_preview.command_lines[2].label, "headless-inspect");
    assert_eq!(
        command_preview.command_lines[2].command_line,
        "cargo run -q -p app-headless -- gba-cartridge-inspect --cartridge-rom-file \"C:/Projects/Dolrus/external-roms/Golden Sun.gba\""
    );
    assert!(command_preview.preview_message.is_none());
}

#[test]
fn build_main_window_command_lines_return_retry_and_headless_commands_for_the_last_attempt() {
    let command_lines = build_main_window_command_lines(Some(&build_test_launch_plan()));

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
    assert!(
        command_lines[1]
            .command_line
            .contains("--visible-frame-publications 1")
    );
}

#[test]
fn build_main_window_command_lines_return_no_commands_without_a_launch_attempt() {
    assert!(build_main_window_command_lines(None).is_empty());
}

#[test]
fn build_gc_wii_diagnostics_command_lines_include_current_selection_and_last_successful_bundle_when_they_differ() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-current-selection-command-preview");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    let stale_result = build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "stale-result",
        PathBuf::from("C:/roms/Stale Disc.gcm"),
        None,
        "C:/captures/stale",
        "GameCube",
        "GSTL01",
        "Stale Result",
    );
    let current_disc_file_path = PathBuf::from("C:/roms/Current Disc.gcm");
    let current_ipl_file_path = PathBuf::from("C:/roms/gc-ipl.bin");

    main_window_state.last_gc_wii_diagnostics_result = Some(stale_result);
    main_window_state.set_selected_gc_wii_disc_file_path(current_disc_file_path.clone());
    main_window_state.set_selected_gamecube_ipl_file_path(current_ipl_file_path.clone());
    main_window_state.set_gc_wii_maximum_apploader_callback_instruction_count(42);
    main_window_state.set_gc_wii_main_dol_instruction_count(18);
    main_window_state.set_gc_wii_main_dol_trace_instruction_count(5);
    main_window_state.set_gc_wii_main_dol_read_capture_limit(6);
    main_window_state.set_gc_wii_main_dol_write_capture_limit(4);
    main_window_state.enable_gc_wii_main_dol_capture_address_range();
    main_window_state.set_gc_wii_main_dol_capture_address_range_start(0x8000_3204);
    main_window_state.set_gc_wii_main_dol_capture_address_range_end_exclusive(0x8000_320C);
    main_window_state.gc_wii_common_key_input_index = 1;
    main_window_state.gc_wii_common_key_input_hex = "0x4242_4242_4242_4242_4242_4242_4242_4242".to_owned();
    main_window_state.add_or_update_gc_wii_common_key_from_input();

    let command_lines = main_window_state.build_gc_wii_diagnostics_command_lines();
    let expected_current_direct_boot_state_artifact_file_path = gc_wii_direct_boot_state_artifact_file_path(
        temporary_repository_root.join("dolrus").as_path(),
        &main_window_state
            .build_current_gc_wii_diagnostics_plan()
            .unwrap(),
    );
    let expected_current_direct_main_dol_artifact_file_path = gc_wii_direct_main_dol_step_artifact_file_path(
        temporary_repository_root.join("dolrus").as_path(),
        &main_window_state
            .build_current_gc_wii_diagnostics_plan()
            .unwrap(),
    );
    let expected_last_successful_direct_boot_state_artifact_file_path = gc_wii_direct_boot_state_artifact_file_path(
        temporary_repository_root.join("dolrus").as_path(),
        &main_window_state
            .last_gc_wii_diagnostics_result
            .as_ref()
            .unwrap()
            .diagnostics_plan,
    );
    let expected_last_successful_direct_main_dol_artifact_file_path = gc_wii_direct_main_dol_step_artifact_file_path(
        temporary_repository_root.join("dolrus").as_path(),
        &main_window_state
            .last_gc_wii_diagnostics_result
            .as_ref()
            .unwrap()
            .diagnostics_plan,
    );

    assert_eq!(command_lines.len(), 10);
    assert_eq!(command_lines[0].label, "desktop-current-selection");
    assert_eq!(command_lines[1].label, "headless-current-selection");
    assert_eq!(command_lines[2].label, "headless-current-inspect");
    assert_eq!(command_lines[3].label, "headless-current-boot-state");
    assert_eq!(command_lines[4].label, "headless-current-main-dol-step");
    assert_eq!(command_lines[5].label, "desktop-last-successful");
    assert_eq!(command_lines[6].label, "headless-last-successful");
    assert_eq!(command_lines[7].label, "headless-last-successful-inspect");
    assert_eq!(command_lines[8].label, "headless-last-successful-boot-state");
    assert_eq!(command_lines[9].label, "headless-last-successful-main-dol-step");
    assert!(
        command_lines[0]
            .command_line
            .contains(&current_disc_file_path.display().to_string())
    );
    assert!(
        command_lines[0]
            .command_line
            .contains(&current_ipl_file_path.display().to_string())
    );
    assert!(!command_lines[0].command_line.contains("Stale Disc.gcm"));
    assert!(command_lines[1].command_line.contains("--gamecube-ipl-file"));
    assert!(
        command_lines[1]
            .command_line
            .contains("--max-apploader-callback-instructions 42")
    );
    assert!(
        command_lines[1]
            .command_line
            .contains("--main-dol-instructions 18")
    );
    assert!(
        command_lines[1]
            .command_line
            .contains("--main-dol-trace-instructions 5")
    );
    assert!(
        command_lines[1]
            .command_line
            .contains("--main-dol-read-capture-limit 6")
    );
    assert!(
        command_lines[1]
            .command_line
            .contains("--main-dol-write-capture-limit 4")
    );
    assert!(
        command_lines[1]
            .command_line
            .contains("--main-dol-capture-address-start 0x80003204")
    );
    assert!(
        command_lines[1]
            .command_line
            .contains("--main-dol-capture-address-end 0x8000320C")
    );
    assert!(
        command_lines[1]
            .command_line
            .contains("--wii-common-key 1=42424242424242424242424242424242")
    );
    assert!(command_lines[2].command_line.contains("gc-wii-disc-inspect"));
    assert!(
        command_lines[2]
            .command_line
            .contains(&current_ipl_file_path.display().to_string())
    );
    assert!(
        command_lines[2]
            .command_line
            .contains("--wii-common-key 1=42424242424242424242424242424242")
    );
    assert!(
        !command_lines[2]
            .command_line
            .contains("--diagnostics-directory")
    );
    assert!(command_lines[3].command_line.contains("gc-wii-disc-boot-state"));
    assert!(
        command_lines[3]
            .command_line
            .contains("--max-apploader-callback-instructions 42")
    );
    assert!(
        !command_lines[3]
            .command_line
            .contains("--main-dol-instructions")
    );
    assert!(command_lines[3].command_line.contains(&format!(
        "--launch-capture-json-file {}",
        expected_current_direct_boot_state_artifact_file_path.display()
    )));
    assert!(
        command_lines[4]
            .command_line
            .contains("gc-wii-disc-main-dol-step")
    );
    assert!(
        command_lines[4]
            .command_line
            .contains("--main-dol-instructions 18")
    );
    assert!(command_lines[4].command_line.contains(&format!(
        "--launch-capture-json-file {}",
        expected_current_direct_main_dol_artifact_file_path.display()
    )));
    assert!(command_lines[5].command_line.contains("Stale Disc.gcm"));
    assert!(command_lines[6].command_line.contains("Stale Disc.gcm"));
    assert!(command_lines[7].command_line.contains("gc-wii-disc-inspect"));
    assert!(command_lines[7].command_line.contains("Stale Disc.gcm"));
    assert!(command_lines[8].command_line.contains("gc-wii-disc-boot-state"));
    assert!(command_lines[8].command_line.contains("Stale Disc.gcm"));
    assert!(command_lines[8].command_line.contains(&format!(
        "--launch-capture-json-file {}",
        expected_last_successful_direct_boot_state_artifact_file_path.display()
    )));
    assert!(
        command_lines[9]
            .command_line
            .contains("gc-wii-disc-main-dol-step")
    );
    assert!(command_lines[9].command_line.contains("Stale Disc.gcm"));
    assert!(command_lines[9].command_line.contains(&format!(
        "--launch-capture-json-file {}",
        expected_last_successful_direct_main_dol_artifact_file_path.display()
    )));
    assert!(
        !command_lines[5]
            .command_line
            .contains(&current_disc_file_path.display().to_string())
    );
    assert!(
        !command_lines[6]
            .command_line
            .contains(&current_disc_file_path.display().to_string())
    );
    assert!(
        !command_lines[1]
            .command_line
            .contains("--max-apploader-callback-instructions 256 ")
    );
    assert!(
        !command_lines[1]
            .command_line
            .contains("--main-dol-instructions 1 ")
    );
    assert!(
        !command_lines[1]
            .command_line
            .contains("--main-dol-trace-instructions 0 ")
    );
    assert!(
        !command_lines[1]
            .command_line
            .contains("--main-dol-read-capture-limit 0 ")
    );
    assert!(
        !command_lines[1]
            .command_line
            .contains("--main-dol-write-capture-limit 0 ")
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_gc_wii_diagnostics_command_lines_prefer_repo_disc_queries_for_repo_selections() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-repo-command-preview");
    let repo_disc_file_path = temporary_repository_root
        .join("game_library")
        .join("Wind Waker.gcm");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    fs::write(&repo_disc_file_path, [0x22; 32]).unwrap();
    main_window_state.refresh_gc_wii_browse_catalog().unwrap();
    main_window_state.set_selected_gc_wii_disc_file_path(repo_disc_file_path.clone());

    let diagnostics_options = main_window_state
        .build_current_gc_wii_diagnostics_options()
        .unwrap();
    let command_lines = main_window_state.build_gc_wii_diagnostics_command_lines();

    assert_eq!(diagnostics_options.disc_file_path(), repo_disc_file_path.as_path());
    assert_eq!(diagnostics_options.game_library_gc_wii_disc_query(), Some("Wind Waker.gcm"));
    assert_eq!(command_lines.len(), 5);
    assert!(
        command_lines[0]
            .command_line
            .contains("--game-library-gc-wii-disc \"Wind Waker.gcm\"")
    );
    assert!(
        command_lines[1]
            .command_line
            .contains("--game-library-gc-wii-disc \"Wind Waker.gcm\"")
    );
    assert!(
        command_lines[2]
            .command_line
            .contains("--game-library-gc-wii-disc \"Wind Waker.gcm\"")
    );
    assert!(
        command_lines[3]
            .command_line
            .contains("--game-library-gc-wii-disc \"Wind Waker.gcm\"")
    );
    assert!(
        command_lines[4]
            .command_line
            .contains("--game-library-gc-wii-disc \"Wind Waker.gcm\"")
    );
    assert!(!command_lines[0].command_line.contains("--disc-file"));
    assert!(!command_lines[1].command_line.contains("--disc-file"));
    assert!(!command_lines[2].command_line.contains("--disc-file"));
    assert!(!command_lines[3].command_line.contains("--disc-file"));
    assert!(!command_lines[4].command_line.contains("--disc-file"));

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_gc_wii_diagnostics_command_lines_fall_back_to_the_last_successful_bundle_without_a_live_selection() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-last-successful-command-preview");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    main_window_state.last_gc_wii_diagnostics_result = Some(build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "last-successful",
        PathBuf::from("C:/roms/Mario Galaxy.iso"),
        Some(PathBuf::from("C:/roms/gc-ipl.bin")),
        "C:/captures/last-successful",
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    ));

    let command_lines = main_window_state.build_gc_wii_diagnostics_command_lines();
    let expected_last_successful_direct_boot_state_artifact_file_path = gc_wii_direct_boot_state_artifact_file_path(
        temporary_repository_root.join("dolrus").as_path(),
        &main_window_state
            .last_gc_wii_diagnostics_result
            .as_ref()
            .unwrap()
            .diagnostics_plan,
    );
    let expected_last_successful_direct_main_dol_artifact_file_path = gc_wii_direct_main_dol_step_artifact_file_path(
        temporary_repository_root.join("dolrus").as_path(),
        &main_window_state
            .last_gc_wii_diagnostics_result
            .as_ref()
            .unwrap()
            .diagnostics_plan,
    );

    assert_eq!(command_lines.len(), 5);
    assert_eq!(command_lines[0].label, "desktop-last-successful");
    assert_eq!(command_lines[1].label, "headless-last-successful");
    assert_eq!(command_lines[2].label, "headless-last-successful-inspect");
    assert_eq!(command_lines[3].label, "headless-last-successful-boot-state");
    assert_eq!(command_lines[4].label, "headless-last-successful-main-dol-step");
    assert!(command_lines[0].command_line.contains("Mario Galaxy.iso"));
    assert!(command_lines[1].command_line.contains("Mario Galaxy.iso"));
    assert!(command_lines[2].command_line.contains("Mario Galaxy.iso"));
    assert!(command_lines[3].command_line.contains("Mario Galaxy.iso"));
    assert!(command_lines[4].command_line.contains("Mario Galaxy.iso"));
    assert!(command_lines[0].command_line.contains("--gamecube-ipl-file"));
    assert!(command_lines[1].command_line.contains("--gamecube-ipl-file"));
    assert!(command_lines[2].command_line.contains("--gamecube-ipl-file"));
    assert!(command_lines[3].command_line.contains("--gamecube-ipl-file"));
    assert!(command_lines[4].command_line.contains("--gamecube-ipl-file"));
    assert!(command_lines[3].command_line.contains(&format!(
        "--launch-capture-json-file {}",
        expected_last_successful_direct_boot_state_artifact_file_path.display()
    )));
    assert!(command_lines[4].command_line.contains(&format!(
        "--launch-capture-json-file {}",
        expected_last_successful_direct_main_dol_artifact_file_path.display()
    )));

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_gc_wii_diagnostics_command_lines_do_not_duplicate_the_last_successful_bundle_when_the_live_selection_matches() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-matching-command-preview");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    let matching_disc_file_path = PathBuf::from("C:/roms/Mario Galaxy.iso");
    let matching_ipl_file_path = PathBuf::from("C:/roms/gc-ipl.bin");
    let mut diagnostics_result = build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "matching-last-successful",
        matching_disc_file_path.clone(),
        Some(matching_ipl_file_path.clone()),
        "C:/captures/matching-last-successful",
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    );
    diagnostics_result.diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
        &temporary_repository_root.join("dolrus"),
        &AppDesktopGcWiiDiscDiagnosticsOptions::new(matching_disc_file_path.clone()).with_gamecube_ipl_file_path(matching_ipl_file_path.clone()),
    )
    .unwrap();
    main_window_state.last_gc_wii_diagnostics_result = Some(diagnostics_result);
    main_window_state.set_selected_gc_wii_disc_file_path(matching_disc_file_path);
    main_window_state.set_selected_gamecube_ipl_file_path(matching_ipl_file_path);

    let command_lines = main_window_state.build_gc_wii_diagnostics_command_lines();

    assert_eq!(command_lines.len(), 5);
    assert_eq!(command_lines[0].label, "desktop-current-selection");
    assert_eq!(command_lines[1].label, "headless-current-selection");
    assert_eq!(command_lines[2].label, "headless-current-inspect");
    assert_eq!(command_lines[3].label, "headless-current-boot-state");
    assert_eq!(command_lines[4].label, "headless-current-main-dol-step");
    assert!(
        !command_lines
            .iter()
            .any(|command_line| command_line.label == "desktop-last-successful")
    );
    assert!(
        !command_lines
            .iter()
            .any(|command_line| command_line.label == "headless-last-successful")
    );
    assert!(
        !command_lines
            .iter()
            .any(|command_line| command_line.label == "headless-last-successful-inspect")
    );
    assert!(
        !command_lines
            .iter()
            .any(|command_line| command_line.label == "headless-last-successful-boot-state")
    );
    assert!(
        !command_lines
            .iter()
            .any(|command_line| command_line.label == "headless-last-successful-main-dol-step")
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_gc_wii_diagnostics_command_lines_do_not_duplicate_the_last_successful_bundle_when_stale_last_result_paths_recover_to_the_live_selection() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-matching-command-preview-stale-paths");
    let mut main_window_state = AppDesktopMainWindowState::new(temporary_repository_root.join("dolrus"), build_test_browse_catalog());
    let recovered_disc_file_path = temporary_repository_root.join("discs").join("Mario Galaxy.iso");
    let recovered_ipl_file_path = temporary_repository_root.join("bios").join("gc-ipl.bin");
    let recovered_diagnostics_directory_path = temporary_repository_root
        .join("captures")
        .join("app-desktop-gc-wii-disc-diagnostics");
    let stale_disc_file_path = PathBuf::from("X:/old-root/discs/Mario Galaxy.iso");
    let stale_ipl_file_path = PathBuf::from("X:/old-root/bios/gc-ipl.bin");
    let stale_diagnostics_directory_path = PathBuf::from("X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics");
    fs::create_dir_all(recovered_disc_file_path.parent().unwrap()).unwrap();
    fs::create_dir_all(recovered_ipl_file_path.parent().unwrap()).unwrap();
    fs::create_dir_all(&recovered_diagnostics_directory_path).unwrap();
    fs::write(&recovered_disc_file_path, [0x00; 32]).unwrap();
    fs::write(&recovered_ipl_file_path, [0x11; 32]).unwrap();

    let mut diagnostics_result = build_test_gc_wii_diagnostics_result(
        &temporary_repository_root,
        "gc-wii-matching-command-preview-stale-paths",
        stale_disc_file_path.clone(),
        Some(stale_ipl_file_path.clone()),
        &recovered_diagnostics_directory_path.display().to_string(),
        "Wii",
        "RMGE01",
        "Mario Galaxy",
    );
    diagnostics_result.diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
        &temporary_repository_root.join("dolrus"),
        &AppDesktopGcWiiDiscDiagnosticsOptions::new(stale_disc_file_path)
            .with_gamecube_ipl_file_path(stale_ipl_file_path)
            .with_diagnostics_directory_path(stale_diagnostics_directory_path),
    )
    .unwrap();
    main_window_state.last_gc_wii_diagnostics_result = Some(diagnostics_result);
    main_window_state.set_selected_gc_wii_disc_file_path(recovered_disc_file_path);
    main_window_state.set_selected_gamecube_ipl_file_path(recovered_ipl_file_path);

    let command_lines = main_window_state.build_gc_wii_diagnostics_command_lines();

    assert_eq!(command_lines.len(), 5);
    assert_eq!(command_lines[0].label, "desktop-current-selection");
    assert_eq!(command_lines[1].label, "headless-current-selection");
    assert_eq!(command_lines[2].label, "headless-current-inspect");
    assert_eq!(command_lines[3].label, "headless-current-boot-state");
    assert_eq!(command_lines[4].label, "headless-current-main-dol-step");
    assert!(
        !command_lines
            .iter()
            .any(|command_line| command_line.label == "desktop-last-successful")
    );
    assert!(
        !command_lines
            .iter()
            .any(|command_line| command_line.label == "headless-last-successful")
    );
    assert!(
        !command_lines
            .iter()
            .any(|command_line| command_line.label == "headless-last-successful-inspect")
    );
    assert!(
        !command_lines
            .iter()
            .any(|command_line| command_line.label == "headless-last-successful-boot-state")
    );
    assert!(
        !command_lines
            .iter()
            .any(|command_line| command_line.label == "headless-last-successful-main-dol-step")
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn build_current_gc_wii_diagnostics_options_include_the_selected_main_dol_controls() {
    let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());
    main_window_state.set_selected_gc_wii_disc_file_path(PathBuf::from("C:/roms/Mario Galaxy.iso"));
    main_window_state.set_gc_wii_maximum_apploader_callback_instruction_count(144);
    main_window_state.set_gc_wii_main_dol_instruction_count(27);
    main_window_state.set_gc_wii_main_dol_trace_instruction_count(5);
    main_window_state.set_gc_wii_main_dol_read_capture_limit(9);
    main_window_state.set_gc_wii_main_dol_write_capture_limit(7);
    main_window_state.enable_gc_wii_main_dol_capture_address_range();
    main_window_state.set_gc_wii_main_dol_capture_address_range_start(0x8000_3204);
    main_window_state.set_gc_wii_main_dol_capture_address_range_end_exclusive(0x8000_3214);
    main_window_state.gc_wii_common_key_input_index = 1;
    main_window_state.gc_wii_common_key_input_hex = "42424242424242424242424242424242".to_owned();
    main_window_state.add_or_update_gc_wii_common_key_from_input();

    let diagnostics_options = main_window_state
        .build_current_gc_wii_diagnostics_options()
        .unwrap();

    assert_eq!(diagnostics_options.disc_file_path(), Path::new("C:/roms/Mario Galaxy.iso"));
    assert_eq!(diagnostics_options.maximum_apploader_callback_instruction_count(), 144);
    assert_eq!(diagnostics_options.main_dol_instruction_count(), 27);
    assert_eq!(diagnostics_options.main_dol_trace_instruction_count(), 5);
    assert_eq!(diagnostics_options.main_dol_read_capture_limit(), 9);
    assert_eq!(diagnostics_options.main_dol_write_capture_limit(), 7);
    assert_eq!(diagnostics_options.main_dol_capture_address_range(), Some((0x8000_3204, 0x8000_3214)));
    assert_eq!(diagnostics_options.wii_common_keys(), &[(1, [0x42; 16])]);
}

#[test]
fn add_or_update_gc_wii_common_key_from_input_replaces_existing_indexes_and_normalizes_hex() {
    let mut main_window_state = AppDesktopMainWindowState::new(PathBuf::from("C:/Projects/Dolrus/dolrus"), build_test_browse_catalog());

    main_window_state.gc_wii_common_key_input_index = 1;
    main_window_state.gc_wii_common_key_input_hex = "0x4242_4242_4242_4242_4242_4242_4242_4242".to_owned();
    main_window_state.add_or_update_gc_wii_common_key_from_input();

    assert_eq!(main_window_state.gc_wii_diagnostics_selection.wii_common_keys(), &[(1, [0x42; 16])]);
    assert_eq!(main_window_state.gc_wii_common_key_input_hex, "42424242424242424242424242424242");

    main_window_state.gc_wii_common_key_input_hex = "43434343434343434343434343434343".to_owned();
    main_window_state.add_or_update_gc_wii_common_key_from_input();

    assert_eq!(main_window_state.gc_wii_diagnostics_selection.wii_common_keys(), &[(1, [0x43; 16])]);
}

#[test]
fn build_selection_source_summary_lines_use_console_ordered_source_entries() {
    let selection_summary_lines =
        build_selection_source_summary_lines("Current repo selection", &["Golden Sun.gba".to_owned(), "Metroid Fusion.gba".to_owned()]);

    assert_eq!(
        selection_summary_lines,
        vec![
            "Current repo selection: 2 games.".to_owned(),
            "Golden Sun.gba".to_owned(),
            "Metroid Fusion.gba".to_owned(),
        ]
    );
}

#[test]
fn build_launch_plan_selection_summary_lines_include_save_and_render_outputs() {
    let selection_summary_lines = build_launch_plan_selection_summary_lines("Current picked-file selection", &build_test_launch_plan());

    assert_eq!(
        selection_summary_lines,
        vec![
            "Current picked-file selection: 2 games.".to_owned(),
            "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba".to_owned(),
            "C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba".to_owned(),
            "Render output (bitmap): C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp".to_owned(),
        ]
    );
}

#[test]
fn execute_gba_launch_plan_for_native_main_window_runs_the_headless_bridge_before_loading_the_bitmap_capture() {
    let launch_plan = build_test_launch_plan();
    let launch_result = execute_gba_launch_plan_for_native_main_window_with_executor(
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
        |_working_directory, _html_viewer_file_path| {
            panic!("bitmap launches should not open an HTML viewer");
        },
    )
    .unwrap();

    assert_eq!(launch_result.launch_plan, launch_plan);
    assert_eq!(launch_result.headless_output, "Published frames: 2.");
    assert_eq!(launch_result.bitmap_capture.as_ref().unwrap().width(), 480);
    assert_eq!(launch_result.bitmap_capture.as_ref().unwrap().height(), 320);
}

#[test]
fn execute_gba_launch_plan_for_native_main_window_propagates_bitmap_load_failures() {
    let error = execute_gba_launch_plan_for_native_main_window_with_executor(
        Path::new("C:/Projects/Dolrus/dolrus"),
        build_test_launch_plan(),
        |_working_directory, _received_launch_plan| Ok("Published frames: 1.".to_owned()),
        |_bitmap_file_path| Err(DolrusError::new("bitmap load failed")),
        |_working_directory, _html_viewer_file_path| {
            panic!("bitmap launch failure test should not open an HTML viewer");
        },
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
                cartridge_rom_query: build_test_browse_query(first_rom_file_path),
                cartridge_rom_file_path: first_rom_file_path.to_path_buf(),
                cartridge_save_file_path: first_rom_file_path.with_extension("sav"),
                cartridge_save_file_exists: false,
                inspection: None,
                inspection_error_message: None,
            },
            AppDesktopGbaBrowseEntry {
                cartridge_rom_file_name: "Metroid Fusion.gba".to_owned(),
                cartridge_rom_query: build_test_browse_query(second_rom_file_path),
                cartridge_rom_file_path: second_rom_file_path.to_path_buf(),
                cartridge_save_file_path: second_rom_file_path.with_extension("sav"),
                cartridge_save_file_exists: true,
                inspection: None,
                inspection_error_message: None,
            },
        ],
        unavailable_reason: None,
    }
}

fn build_test_browse_query(rom_file_path: &Path) -> String {
    let normalized_rom_file_path = rom_file_path.to_string_lossy().replace('\\', "/");
    normalized_rom_file_path
        .split("/game_library/gba/")
        .nth(1)
        .map(str::to_owned)
        .unwrap_or_else(|| {
            rom_file_path
                .file_name()
                .and_then(|file_name| file_name.to_str())
                .unwrap_or("unknown.gba")
                .to_owned()
        })
}

fn build_test_launch_plan() -> AppDesktopGbaLaunchPlan {
    AppDesktopGbaLaunchPlan {
        console_launch_plans: vec![
            AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: Some("C:/Projects/Dolrus/game_library/gba_bios.bin".into()),
                cartridge_rom_file_path: "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba".into(),
                cartridge_save_file_path: None,
                cartridge_save_output_file_path: "C:/Projects/Dolrus/game_library/gba/Golden Sun.sav".into(),
            },
            AppDesktopGbaConsoleLaunchPlan {
                console_index: 1,
                bios_file_path: Some("C:/Projects/Dolrus/game_library/gba_bios.bin".into()),
                cartridge_rom_file_path: "C:/Projects/Dolrus/game_library/gba/Metroid Fusion.gba".into(),
                cartridge_save_file_path: None,
                cartridge_save_output_file_path: "C:/Projects/Dolrus/game_library/gba/Metroid Fusion.sav".into(),
            },
        ],
        render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
        render_output_file_path: "C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp".into(),
        bitmap_output_file_path: None,
    }
}

fn build_test_launch_result() -> AppDesktopMainWindowLaunchResult {
    AppDesktopMainWindowLaunchResult {
        launch_plan: build_test_launch_plan(),
        headless_output: "Published frames: 2.".to_owned(),
        bitmap_capture: Some(AppDesktopGbaBitmapCapture::new_for_tests(
            "C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp".into(),
            480,
            320,
            vec![0u8; 480 * 320 * 4],
        )),
        bitmap_viewer_open_error_message: None,
        opened_html_viewer_file_path: None,
        html_viewer_open_error_message: None,
    }
}

fn build_test_html_launch_result() -> AppDesktopMainWindowLaunchResult {
    AppDesktopMainWindowLaunchResult {
        launch_plan: AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: Some("C:/Projects/Dolrus/game_library/gba_bios.bin".into()),
                cartridge_rom_file_path: "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba".into(),
                cartridge_save_file_path: None,
                cartridge_save_output_file_path: "C:/Projects/Dolrus/game_library/gba/Golden Sun.sav".into(),
            }],
            render_output_kind: AppDesktopGbaRenderOutputKind::HtmlViewer,
            render_output_file_path: "C:/Projects/Dolrus/captures/app-desktop-gba-session.html".into(),
            bitmap_output_file_path: None,
        },
        headless_output: "Published frames: 1.".to_owned(),
        bitmap_capture: None,
        bitmap_viewer_open_error_message: None,
        opened_html_viewer_file_path: None,
        html_viewer_open_error_message: None,
    }
}

fn build_test_html_and_bitmap_launch_result() -> AppDesktopMainWindowLaunchResult {
    AppDesktopMainWindowLaunchResult {
        launch_plan: AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: Some("C:/Projects/Dolrus/game_library/gba_bios.bin".into()),
                cartridge_rom_file_path: "C:/Projects/Dolrus/game_library/gba/Golden Sun.gba".into(),
                cartridge_save_file_path: None,
                cartridge_save_output_file_path: "C:/Projects/Dolrus/game_library/gba/Golden Sun.sav".into(),
            }],
            render_output_kind: AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture,
            render_output_file_path: "C:/Projects/Dolrus/captures/app-desktop-gba-session.html".into(),
            bitmap_output_file_path: Some("C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp".into()),
        },
        headless_output: "Published frames: 1.".to_owned(),
        bitmap_capture: Some(AppDesktopGbaBitmapCapture::new_for_tests(
            "C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp".into(),
            480,
            320,
            vec![0u8; 480 * 320 * 4],
        )),
        bitmap_viewer_open_error_message: None,
        opened_html_viewer_file_path: None,
        html_viewer_open_error_message: None,
    }
}

pub(super) fn build_test_gc_wii_diagnostics_result(
    temporary_repository_root: &Path,
    test_name: &str,
    disc_file_path: PathBuf,
    gamecube_ipl_file_path: Option<PathBuf>,
    diagnostics_directory_display: &str,
    console_name: &str,
    disc_id: &str,
    game_title: &str,
) -> AppDesktopMainWindowGcWiiDiagnosticsResult {
    let diagnostics_directory_path = create_gc_wii_diagnostics_bundle_directory(temporary_repository_root, test_name);
    let inspection_json_file_path = diagnostics_directory_path.join("inspection.json");
    let boot_state_json_file_path = diagnostics_directory_path.join("boot-state.json");
    let main_dol_step_json_file_path = diagnostics_directory_path.join("main-dol-step.json");

    fs::write(
        &inspection_json_file_path,
        format!(
            r#"{{
  "consoleName": "{console_name}",
  "header": {{
    "discId": "{disc_id}",
    "gameTitle": "{game_title}"
  }}
}}"#
        ),
    )
    .unwrap();
    fs::write(
        &boot_state_json_file_path,
        r#"{
  "launch": {
    "programCounterHex": "0x80003100"
  }
}"#,
    )
    .unwrap();
    fs::write(
        &main_dol_step_json_file_path,
        r#"{
  "launch": {
    "runOutcome": {
      "stopReason": "reached instruction limit"
    }
  }
}"#,
    )
    .unwrap();

    let diagnostics_manifest = GcWiiDiscDiagnosticsManifest {
        capture_format_version: 1,
        disc_file_path: disc_file_path.display().to_string(),
        diagnostics_directory_path: diagnostics_directory_display.to_owned(),
        gamecube_ipl_file_path: gamecube_ipl_file_path
            .as_ref()
            .map(|path| path.display().to_string()),
        maximum_apploader_callback_instruction_count: 0x100,
        main_dol_instruction_count: 1,
        main_dol_trace_instruction_count: 0,
        main_dol_read_capture_limit: 0,
        main_dol_write_capture_limit: 0,
        main_dol_capture_address_range_start_hex: None,
        main_dol_capture_address_range_end_exclusive_hex: None,
        wii_common_key_indexes: Vec::new(),
        inspection_json_file_path: inspection_json_file_path.display().to_string(),
        boot_state_json_file_path: boot_state_json_file_path.display().to_string(),
        main_dol_step_json_file_path: main_dol_step_json_file_path.display().to_string(),
    };
    let manifest_json_file_path = GcWiiDiscDiagnosticsManifest::manifest_json_file_path(&diagnostics_directory_path);
    fs::write(&manifest_json_file_path, serde_json::to_string_pretty(&diagnostics_manifest).unwrap()).unwrap();
    let diagnostics_summary: AppDesktopGcWiiDiscDiagnosticsSummary =
        load_gc_wii_disc_diagnostics_summary(temporary_repository_root.join("dolrus").as_path(), &diagnostics_manifest).unwrap();
    let mut diagnostics_options = AppDesktopGcWiiDiscDiagnosticsOptions::new(disc_file_path);
    diagnostics_options = diagnostics_options.with_diagnostics_directory_path(diagnostics_directory_path.clone());
    if let Some(gamecube_ipl_file_path) = gamecube_ipl_file_path {
        diagnostics_options = diagnostics_options.with_gamecube_ipl_file_path(gamecube_ipl_file_path);
    }
    let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(&temporary_repository_root.join("dolrus"), &diagnostics_options).unwrap();

    AppDesktopMainWindowGcWiiDiagnosticsResult {
        diagnostics_plan,
        diagnostics_manifest,
        diagnostics_summary,
        headless_output: "Dolrus headless GC/Wii disc diagnostics bundle completed.".to_owned(),
        formatted_output: "Dolrus desktop GC/Wii diagnostics completed.".to_owned(),
    }
}

pub(super) fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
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

fn create_gc_wii_diagnostics_bundle_directory(
    temporary_repository_root: &Path,
    test_name: &str,
) -> PathBuf {
    let diagnostics_directory_path = temporary_repository_root
        .join("captures")
        .join(format!("gc-wii-{test_name}"));
    fs::create_dir_all(&diagnostics_directory_path).unwrap();
    diagnostics_directory_path
}

fn create_repository_layout_without_gba_directory(test_name: &str) -> PathBuf {
    let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let temporary_repository_root = std::env::temp_dir().join(format!("dolrus-app-desktop-{test_name}-{}-{unique_suffix}", std::process::id()));

    if temporary_repository_root.exists() {
        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    fs::create_dir_all(temporary_repository_root.join("game_library")).unwrap();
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
