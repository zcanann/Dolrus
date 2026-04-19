use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use emulation_gba_link::GbaGameBoyPlayerJoybusCommand;
use emulation_session_types::SessionId;

use super::{HeadlessAppCommand, HeadlessAppOutputDetail};
use crate::headless_gba_cartridge_inspection::HeadlessGbaCartridgeInspectionRequest;
use crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles;
use crate::headless_gba_linked_session_cartridge_save_writeback_script::{
    HeadlessGbaLinkedSessionCartridgeSaveWritebackScript, HeadlessGbaLinkedSessionCartridgeSaveWritebackStep,
};
use crate::headless_gba_linked_session_input_script::HeadlessGbaLinkedSessionInputScript;
use crate::headless_gba_linked_session_joybus_bootstrap::{
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusBootstrapTarget, HeadlessGbaLinkedSessionJoybusBootstrap,
};
use crate::headless_gba_linked_session_joybus_host_transfer_script::{
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep, HeadlessGbaLinkedSessionJoybusHostTransferScript,
};
use crate::headless_gba_linked_session_joybus_mode_script::{HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep, HeadlessGbaLinkedSessionJoybusModeScript};
use crate::headless_gba_linked_session_joybus_packet_script::{
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep, HeadlessGbaLinkedSessionJoybusPacketScript,
};
use crate::headless_gba_linked_session_program_load_files::HeadlessGbaLinkedSessionProgramLoadFiles;
use crate::headless_gba_linked_session_program_update_files::HeadlessGbaLinkedSessionProgramUpdateFiles;
use crate::headless_gba_linked_session_runner::HeadlessGbaLinkedSessionRunConfiguration;
use crate::headless_gc_wii_disc_boot_state::HeadlessGcWiiDiscBootStateRequest;
use crate::headless_gc_wii_disc_diagnostics::HeadlessGcWiiDiscDiagnosticsRequest;
use crate::headless_gc_wii_disc_inspection::HeadlessGcWiiDiscInspectionRequest;
use crate::headless_gc_wii_disc_main_dol_step::HeadlessGcWiiDiscMainDolStepRequest;

#[test]
fn parse_without_arguments_uses_the_default_gba_linked_run_configuration() {
    let command = HeadlessAppCommand::parse(&[]).unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default(),
            output_detail: HeadlessAppOutputDetail::SummaryOnly,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        }
    );
}

#[test]
fn parse_gba_cartridge_inspect_command_accepts_direct_media_paths() {
    let arguments = vec![
        "gba-cartridge-inspect".to_owned(),
        "--cartridge-rom-file".to_owned(),
        "C:\\roms\\game.gba".to_owned(),
        "--cartridge-save-file".to_owned(),
        "C:\\roms\\game.sav".to_owned(),
        "--e-reader-scan-card-file".to_owned(),
        "C:\\roms\\card-0.raw".to_owned(),
        "--e-reader-scan-card-file".to_owned(),
        "C:\\roms\\card-1.raw".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::InspectGbaCartridge {
            inspection_request: HeadlessGbaCartridgeInspectionRequest::new("C:\\roms\\game.gba".to_owned())
                .with_cartridge_save_file_path("C:\\roms\\game.sav".to_owned())
                .with_e_reader_scan_card_file_path("C:\\roms\\card-0.raw".to_owned())
                .with_e_reader_scan_card_file_path("C:\\roms\\card-1.raw".to_owned()),
        }
    );
}

#[test]
fn parse_gba_cartridge_inspect_command_can_resolve_repo_game_library_media() {
    let temporary_repository_root = create_temporary_repository_layout("cartridge-inspect-game-library");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
    let cartridge_rom_file_path = gba_game_library_directory.join("Pokemon Emerald.gba");
    let cartridge_save_file_path = gba_game_library_directory.join("Pokemon Emerald.sav");

    fs::write(&cartridge_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    fs::write(&cartridge_save_file_path, [0x5A; 32]).unwrap();

    let command = HeadlessAppCommand::parse_with_working_directory(
        &[
            "gba-cartridge-inspect".to_owned(),
            "--game-library-gba-rom".to_owned(),
            "emerald".to_owned(),
            "--game-library-gba-save".to_owned(),
        ],
        &nested_working_directory,
    )
    .unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::InspectGbaCartridge {
            inspection_request: HeadlessGbaCartridgeInspectionRequest::new(cartridge_rom_file_path.display().to_string())
                .with_cartridge_save_file_path(cartridge_save_file_path.display().to_string()),
        }
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn parse_gba_cartridge_inspect_command_rejects_missing_cartridge_rom_media() {
    let error = HeadlessAppCommand::parse(&["gba-cartridge-inspect".to_owned()]).unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected exactly one of --cartridge-rom-file or --game-library-gba-rom for gba-cartridge-inspect"
    );
}

#[test]
fn parse_gba_cartridge_inspect_command_rejects_conflicting_rom_source_flags() {
    let error = HeadlessAppCommand::parse(&[
        "gba-cartridge-inspect".to_owned(),
        "--cartridge-rom-file".to_owned(),
        "C:\\roms\\game.gba".to_owned(),
        "--game-library-gba-rom".to_owned(),
        "game".to_owned(),
    ])
    .unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected at most one of --cartridge-rom-file or --game-library-gba-rom while configuring cartridge ROM media for gba-cartridge-inspect"
    );
}

#[test]
fn parse_gc_wii_disc_inspect_command_accepts_optional_ipl_wii_common_keys_and_inspection_output() {
    let command = HeadlessAppCommand::parse(&[
        "gc-wii-disc-inspect".to_owned(),
        "--disc-file".to_owned(),
        "C:\\roms\\game.iso".to_owned(),
        "--gamecube-ipl-file".to_owned(),
        "C:\\roms\\gc-ipl.bin".to_owned(),
        "--wii-common-key".to_owned(),
        "1=0x42424242424242424242424242424242".to_owned(),
        "--wii-common-key".to_owned(),
        "0=11111111111111111111111111111111".to_owned(),
        "--inspection-json-file".to_owned(),
        "C:\\captures\\inspection.json".to_owned(),
    ])
    .unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::InspectGcWiiDisc {
            inspection_request: HeadlessGcWiiDiscInspectionRequest::new("C:\\roms\\game.iso".to_owned())
                .with_gamecube_ipl_file_path("C:\\roms\\gc-ipl.bin".to_owned())
                .with_wii_common_key(1, [0x42; 16])
                .with_wii_common_key(0, [0x11; 16])
                .with_inspection_json_file_path("C:\\captures\\inspection.json".to_owned()),
        }
    );
}

#[test]
fn parse_gc_wii_disc_inspect_command_accepts_repo_game_library_disc_queries() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-inspect-game-library");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let disc_file_path = temporary_repository_root
        .join("game_library")
        .join("Metroid Prime.iso");

    fs::write(&disc_file_path, [0x5A; 32]).unwrap();

    let command = HeadlessAppCommand::parse_with_working_directory(
        &[
            "gc-wii-disc-inspect".to_owned(),
            "--game-library-gc-wii-disc".to_owned(),
            "metroid".to_owned(),
        ],
        &nested_working_directory,
    )
    .unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::InspectGcWiiDisc {
            inspection_request: HeadlessGcWiiDiscInspectionRequest::new(disc_file_path.display().to_string()),
        }
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn parse_gc_wii_disc_inspect_command_rejects_missing_disc_media() {
    let error = HeadlessAppCommand::parse(&["gc-wii-disc-inspect".to_owned()]).unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected exactly one of --disc-file or --game-library-gc-wii-disc for gc-wii-disc-inspect"
    );
}

#[test]
fn parse_gc_wii_disc_inspect_command_rejects_conflicting_disc_source_flags() {
    let error = HeadlessAppCommand::parse(&[
        "gc-wii-disc-inspect".to_owned(),
        "--disc-file".to_owned(),
        "C:\\roms\\game.iso".to_owned(),
        "--game-library-gc-wii-disc".to_owned(),
        "metroid".to_owned(),
    ])
    .unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected exactly one of --disc-file or --game-library-gc-wii-disc for gc-wii-disc-inspect"
    );
}

#[test]
fn parse_gc_wii_disc_inspect_command_rejects_invalid_wii_common_key_lengths() {
    let error = HeadlessAppCommand::parse(&[
        "gc-wii-disc-inspect".to_owned(),
        "--disc-file".to_owned(),
        "C:\\roms\\game.iso".to_owned(),
        "--wii-common-key".to_owned(),
        "1=1234".to_owned(),
    ])
    .unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected exactly 32 hex digits for --wii-common-key, but received '1234'"
    );
}

#[test]
fn parse_gc_wii_disc_boot_state_command_accepts_optional_ipl_common_keys_instruction_budget_and_launch_capture_output() {
    let command = HeadlessAppCommand::parse(&[
        "gc-wii-disc-boot-state".to_owned(),
        "--disc-file".to_owned(),
        "C:\\roms\\game.iso".to_owned(),
        "--gamecube-ipl-file".to_owned(),
        "C:\\roms\\gc-ipl.bin".to_owned(),
        "--wii-common-key".to_owned(),
        "1=0x42424242424242424242424242424242".to_owned(),
        "--max-apploader-callback-instructions".to_owned(),
        "512".to_owned(),
        "--launch-capture-json-file".to_owned(),
        "C:\\captures\\boot-launch.json".to_owned(),
    ])
    .unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::BootGcWiiDiscState {
            boot_state_request: HeadlessGcWiiDiscBootStateRequest::new("C:\\roms\\game.iso".to_owned())
                .with_gamecube_ipl_file_path("C:\\roms\\gc-ipl.bin".to_owned())
                .with_wii_common_key(1, [0x42; 16])
                .with_maximum_apploader_callback_instruction_count(512)
                .with_launch_capture_json_file_path("C:\\captures\\boot-launch.json".to_owned()),
        }
    );
}

#[test]
fn parse_gc_wii_disc_boot_state_command_accepts_repo_game_library_disc_queries() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-boot-state-game-library");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let disc_file_path = temporary_repository_root
        .join("game_library")
        .join("Mario Galaxy.iso");

    fs::write(&disc_file_path, [0x42; 32]).unwrap();

    let command = HeadlessAppCommand::parse_with_working_directory(
        &[
            "gc-wii-disc-boot-state".to_owned(),
            "--game-library-gc-wii-disc".to_owned(),
            "galaxy".to_owned(),
        ],
        &nested_working_directory,
    )
    .unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::BootGcWiiDiscState {
            boot_state_request: HeadlessGcWiiDiscBootStateRequest::new(disc_file_path.display().to_string()),
        }
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn parse_gc_wii_disc_boot_state_command_rejects_missing_disc_media() {
    let error = HeadlessAppCommand::parse(&["gc-wii-disc-boot-state".to_owned()]).unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected exactly one of --disc-file or --game-library-gc-wii-disc for gc-wii-disc-boot-state"
    );
}

#[test]
fn parse_gc_wii_disc_diagnostics_command_accepts_bundled_gc_wii_options() {
    let command = HeadlessAppCommand::parse(&[
        "gc-wii-disc-diagnostics".to_owned(),
        "--disc-file".to_owned(),
        "C:\\roms\\game.iso".to_owned(),
        "--diagnostics-directory".to_owned(),
        "C:\\captures\\gc-wii".to_owned(),
        "--gamecube-ipl-file".to_owned(),
        "C:\\roms\\gc-ipl.bin".to_owned(),
        "--wii-common-key".to_owned(),
        "1=0x42424242424242424242424242424242".to_owned(),
        "--max-apploader-callback-instructions".to_owned(),
        "512".to_owned(),
        "--main-dol-instructions".to_owned(),
        "18".to_owned(),
        "--main-dol-trace-instructions".to_owned(),
        "4".to_owned(),
        "--main-dol-read-capture-limit".to_owned(),
        "3".to_owned(),
        "--main-dol-write-capture-limit".to_owned(),
        "2".to_owned(),
        "--main-dol-capture-address-start".to_owned(),
        "0x80003204".to_owned(),
        "--main-dol-capture-address-end".to_owned(),
        "0x80003206".to_owned(),
    ])
    .unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGcWiiDiscDiagnostics {
            diagnostics_request: HeadlessGcWiiDiscDiagnosticsRequest::new("C:\\roms\\game.iso".to_owned(), "C:\\captures\\gc-wii".to_owned(),)
                .with_gamecube_ipl_file_path("C:\\roms\\gc-ipl.bin".to_owned())
                .with_wii_common_key(1, [0x42; 16])
                .with_maximum_apploader_callback_instruction_count(512)
                .with_main_dol_instruction_count(18)
                .with_main_dol_trace_instruction_count(4)
                .with_main_dol_read_capture_limit(3)
                .with_main_dol_write_capture_limit(2)
                .with_main_dol_capture_address_range(0x8000_3204, 0x8000_3206),
        }
    );
}

#[test]
fn parse_gc_wii_disc_diagnostics_command_accepts_repo_game_library_disc_queries() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-diagnostics-game-library");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let disc_file_path = temporary_repository_root
        .join("game_library")
        .join("Wind Waker.gcm");

    fs::write(&disc_file_path, [0x24; 32]).unwrap();

    let command = HeadlessAppCommand::parse_with_working_directory(
        &[
            "gc-wii-disc-diagnostics".to_owned(),
            "--game-library-gc-wii-disc".to_owned(),
            "wind".to_owned(),
            "--diagnostics-directory".to_owned(),
            "C:\\captures\\gc-wii".to_owned(),
        ],
        &nested_working_directory,
    )
    .unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGcWiiDiscDiagnostics {
            diagnostics_request: HeadlessGcWiiDiscDiagnosticsRequest::new(disc_file_path.display().to_string(), "C:\\captures\\gc-wii".to_owned(),),
        }
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn parse_gc_wii_disc_diagnostics_command_rejects_missing_diagnostics_directory() {
    let error = HeadlessAppCommand::parse(&[
        "gc-wii-disc-diagnostics".to_owned(),
        "--disc-file".to_owned(),
        "C:\\roms\\game.iso".to_owned(),
    ])
    .unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected --diagnostics-directory PATH for gc-wii-disc-diagnostics"
    );
}

#[test]
fn parse_gc_wii_disc_diagnostics_command_rejects_partial_capture_address_ranges() {
    let error = HeadlessAppCommand::parse(&[
        "gc-wii-disc-diagnostics".to_owned(),
        "--disc-file".to_owned(),
        "C:\\roms\\game.iso".to_owned(),
        "--diagnostics-directory".to_owned(),
        "C:\\captures\\gc-wii".to_owned(),
        "--main-dol-capture-address-start".to_owned(),
        "0x80003204".to_owned(),
    ])
    .unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected both --main-dol-capture-address-start and --main-dol-capture-address-end together for gc-wii-disc-diagnostics"
    );
}

#[test]
fn parse_gc_wii_disc_main_dol_step_command_accepts_optional_ipl_common_keys_and_instruction_budgets() {
    let command = HeadlessAppCommand::parse(&[
        "gc-wii-disc-main-dol-step".to_owned(),
        "--disc-file".to_owned(),
        "C:\\roms\\game.iso".to_owned(),
        "--gamecube-ipl-file".to_owned(),
        "C:\\roms\\gc-ipl.bin".to_owned(),
        "--wii-common-key".to_owned(),
        "1=0x42424242424242424242424242424242".to_owned(),
        "--max-apploader-callback-instructions".to_owned(),
        "512".to_owned(),
        "--main-dol-instructions".to_owned(),
        "18".to_owned(),
        "--main-dol-trace-instructions".to_owned(),
        "4".to_owned(),
        "--main-dol-read-capture-limit".to_owned(),
        "3".to_owned(),
        "--main-dol-write-capture-limit".to_owned(),
        "2".to_owned(),
        "--main-dol-capture-address-start".to_owned(),
        "0x80003204".to_owned(),
        "--main-dol-capture-address-end".to_owned(),
        "0x80003206".to_owned(),
        "--launch-capture-json-file".to_owned(),
        "C:\\captures\\launch.json".to_owned(),
    ])
    .unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::StepGcWiiDiscMainDol {
            step_request: HeadlessGcWiiDiscMainDolStepRequest::new("C:\\roms\\game.iso".to_owned())
                .with_gamecube_ipl_file_path("C:\\roms\\gc-ipl.bin".to_owned())
                .with_wii_common_key(1, [0x42; 16])
                .with_maximum_apploader_callback_instruction_count(512)
                .with_main_dol_instruction_count(18)
                .with_main_dol_trace_instruction_count(4)
                .with_main_dol_read_capture_limit(3)
                .with_main_dol_write_capture_limit(2)
                .with_main_dol_capture_address_range(0x8000_3204, 0x8000_3206)
                .with_launch_capture_json_file_path("C:\\captures\\launch.json".to_owned()),
        }
    );
}

#[test]
fn parse_gc_wii_disc_main_dol_step_command_accepts_repo_game_library_disc_queries() {
    let temporary_repository_root = create_temporary_repository_layout("gc-wii-main-dol-step-game-library");
    let nested_working_directory = temporary_repository_root.join("dolrus");
    let disc_file_path = temporary_repository_root
        .join("game_library")
        .join("Resident Evil 4.wbfs");

    fs::write(&disc_file_path, [0x11; 32]).unwrap();

    let command = HeadlessAppCommand::parse_with_working_directory(
        &[
            "gc-wii-disc-main-dol-step".to_owned(),
            "--game-library-gc-wii-disc".to_owned(),
            "resident evil 4".to_owned(),
        ],
        &nested_working_directory,
    )
    .unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::StepGcWiiDiscMainDol {
            step_request: HeadlessGcWiiDiscMainDolStepRequest::new(disc_file_path.display().to_string()),
        }
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn parse_gc_wii_disc_main_dol_step_command_rejects_partial_capture_address_ranges() {
    let error = HeadlessAppCommand::parse(&[
        "gc-wii-disc-main-dol-step".to_owned(),
        "--disc-file".to_owned(),
        "C:\\roms\\game.iso".to_owned(),
        "--main-dol-capture-address-start".to_owned(),
        "0x80003204".to_owned(),
    ])
    .unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected both --main-dol-capture-address-start and --main-dol-capture-address-end together for gc-wii-disc-main-dol-step"
    );
}

#[test]
fn parse_gc_wii_disc_main_dol_step_command_rejects_missing_disc_media() {
    let error = HeadlessAppCommand::parse(&["gc-wii-disc-main-dol-step".to_owned()]).unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected exactly one of --disc-file or --game-library-gc-wii-disc for gc-wii-disc-main-dol-step"
    );
}

#[test]
fn parse_step_scoped_cartridge_save_output_files_into_a_writeback_script() {
    let command = HeadlessAppCommand::parse(&[
        "gba-linked-step-batch".to_owned(),
        "--cartridge-rom-file".to_owned(),
        "1=C:\\roms\\game.gba".to_owned(),
        "--cartridge-save-output-file-step".to_owned(),
        "1=2=C:\\roms\\before-replace.sav".to_owned(),
    ])
    .unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_target_session_step_count(1)
                .with_machine_count(2),
            output_detail: HeadlessAppOutputDetail::SummaryOnly,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default()
                .with_cartridge_rom_file_path(1, "C:\\roms\\game.gba")
                .unwrap(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default()
                .with_writeback_step(HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(1, 2, "C:\\roms\\before-replace.sav",))
                .unwrap(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        }
    );
}

#[test]
fn parse_accepts_step_scoped_cartridge_save_output_files_when_a_cartridge_is_already_loaded() {
    let command = HeadlessAppCommand::parse(&[
        "gba-linked-step-batch".to_owned(),
        "--session-steps".to_owned(),
        "1".to_owned(),
        "--cartridge-rom-file".to_owned(),
        "0=C:\\roms\\game.gba".to_owned(),
        "--cartridge-save-output-file-step".to_owned(),
        "0=0=C:\\captures\\before-step.sav".to_owned(),
    ])
    .unwrap();

    match command {
        HeadlessAppCommand::RunGbaLinkedSession {
            program_load_files,
            cartridge_save_writeback_script,
            ..
        } => {
            assert!(program_load_files.has_cartridge_rom_file_for_console(0));
            assert_eq!(cartridge_save_writeback_script.highest_configured_console_index(), Some(0));
        }
        other_command => panic!("expected a linked-session run command, received {other_command:?}"),
    }
}

#[test]
fn parse_rejects_step_scoped_cartridge_save_output_files_without_an_earlier_cartridge() {
    let error = HeadlessAppCommand::parse(&[
        "gba-linked-step-batch".to_owned(),
        "--session-steps".to_owned(),
        "1".to_owned(),
        "--cartridge-rom-file-step".to_owned(),
        "0=0=C:\\roms\\game.gba".to_owned(),
        "--cartridge-save-output-file-step".to_owned(),
        "0=0=C:\\captures\\before-load.sav".to_owned(),
    ])
    .unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected GBA console 0 to already have a cartridge ROM before session step 0 when --cartridge-save-output-file-step was configured"
    );
}

#[test]
fn parse_gba_linked_run_command_accepts_explicit_configuration() {
    let arguments = vec![
        "gba-linked-run".to_owned(),
        "--session-id".to_owned(),
        "9".to_owned(),
        "--gba-count".to_owned(),
        "2".to_owned(),
        "--cycles-per-step".to_owned(),
        "4096".to_owned(),
        "--completed-frame-publications".to_owned(),
        "3".to_owned(),
        "--max-session-steps".to_owned(),
        "12".to_owned(),
        "--detailed-report".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_session_id(SessionId(9))
                .with_machine_count(2)
                .with_elapsed_cycles_per_step(4096)
                .with_target_completed_frame_publication_count(3)
                .with_max_session_step_count(12),
            output_detail: HeadlessAppOutputDetail::DetailedReport,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        }
    );
}

#[test]
fn parse_gba_linked_run_command_accepts_diagnostic_reports() {
    let arguments = vec![
        "gba-linked-run".to_owned(),
        "--completed-frame-publications".to_owned(),
        "3".to_owned(),
        "--diagnostic-report".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default().with_target_completed_frame_publication_count(3),
            output_detail: HeadlessAppOutputDetail::DiagnosticReport,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        }
    );
}

#[test]
fn parse_gba_linked_run_command_accepts_a_maximum_session_step_limit() {
    let command = HeadlessAppCommand::parse(&[
        "gba-linked-run".to_owned(),
        "--completed-frame-publications".to_owned(),
        "4".to_owned(),
        "--max-session-steps".to_owned(),
        "25".to_owned(),
    ])
    .unwrap();

    match command {
        HeadlessAppCommand::RunGbaLinkedSession { configuration, .. } => {
            assert_eq!(
                configuration,
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_target_completed_frame_publication_count(4)
                    .with_max_session_step_count(25)
            );
        }
        other_command => panic!("expected a linked-session run command, received {other_command:?}"),
    }
}

#[test]
fn parse_gba_linked_run_command_accepts_visible_frame_targets() {
    let command = HeadlessAppCommand::parse(&[
        "gba-linked-run".to_owned(),
        "--visible-frame-publications".to_owned(),
        "2".to_owned(),
        "--max-session-steps".to_owned(),
        "25".to_owned(),
    ])
    .unwrap();

    match command {
        HeadlessAppCommand::RunGbaLinkedSession { configuration, .. } => {
            assert_eq!(
                configuration,
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_target_visible_frame_publication_count(2)
                    .with_max_session_step_count(25)
            );
        }
        other_command => panic!("expected a linked-session run command, received {other_command:?}"),
    }
}

#[test]
fn parse_rejects_mixing_completed_and_visible_frame_targets() {
    let error = HeadlessAppCommand::parse(&[
        "gba-linked-run".to_owned(),
        "--completed-frame-publications".to_owned(),
        "2".to_owned(),
        "--visible-frame-publications".to_owned(),
        "1".to_owned(),
    ])
    .unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected at most one of --completed-frame-publications or --visible-frame-publications for the same run"
    );
}

#[test]
fn parse_rejects_mixing_diagnostic_and_detailed_reports() {
    let error = HeadlessAppCommand::parse(&[
        "gba-linked-run".to_owned(),
        "--diagnostic-report".to_owned(),
        "--detailed-report".to_owned(),
    ])
    .unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected at most one of --diagnostic-report or --detailed-report for the same run"
    );
}

#[test]
fn parse_gba_linked_step_batch_command_accepts_explicit_configuration() {
    let arguments = vec![
        "gba-linked-step-batch".to_owned(),
        "--session-id".to_owned(),
        "7".to_owned(),
        "--gba-count".to_owned(),
        "3".to_owned(),
        "--cycles-per-step".to_owned(),
        "0".to_owned(),
        "--session-steps".to_owned(),
        "5".to_owned(),
        "--detailed-report".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_session_id(SessionId(7))
                .with_machine_count(3)
                .with_elapsed_cycles_per_step(0)
                .with_target_session_step_count(5),
            output_detail: HeadlessAppOutputDetail::DetailedReport,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        }
    );
}

#[test]
fn parse_gba_linked_run_command_can_request_an_html_viewer_export() {
    let arguments = vec![
        "gba-linked-run".to_owned(),
        "--gba-count".to_owned(),
        "2".to_owned(),
        "--render-html-file".to_owned(),
        "C:\\captures\\linked-session.html".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RenderGbaLinkedSessionHtml {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default().with_machine_count(2),
            output_detail: HeadlessAppOutputDetail::SummaryOnly,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            html_viewer_output_file_path: "C:\\captures\\linked-session.html".to_owned(),
            open_html_viewer_after_render: false,
        }
    );
}

#[test]
fn parse_gba_linked_wait_command_can_request_an_html_viewer_export() {
    let arguments = vec![
        "gba-linked-wait-joybus-host-work".to_owned(),
        "--render-html-file".to_owned(),
        "C:\\captures\\wait-viewer.html".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RenderGbaLinkedSessionHtml {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default().with_pending_joybus_host_work_wait(),
            output_detail: HeadlessAppOutputDetail::SummaryOnly,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            html_viewer_output_file_path: "C:\\captures\\wait-viewer.html".to_owned(),
            open_html_viewer_after_render: false,
        }
    );
}

#[test]
fn parse_gba_linked_run_command_can_request_opening_the_rendered_html_viewer() {
    let arguments = vec![
        "gba-linked-run".to_owned(),
        "--gba-count".to_owned(),
        "2".to_owned(),
        "--render-html-file".to_owned(),
        "C:\\captures\\linked-session.html".to_owned(),
        "--open-html-viewer".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RenderGbaLinkedSessionHtml {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default().with_machine_count(2),
            output_detail: HeadlessAppOutputDetail::SummaryOnly,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            html_viewer_output_file_path: "C:\\captures\\linked-session.html".to_owned(),
            open_html_viewer_after_render: true,
        }
    );
}

#[test]
fn parse_gba_linked_run_command_can_request_a_bitmap_capture_export() {
    let arguments = vec![
        "gba-linked-run".to_owned(),
        "--gba-count".to_owned(),
        "2".to_owned(),
        "--render-bitmap-file".to_owned(),
        "C:\\captures\\linked-session.bmp".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RenderGbaLinkedSessionBitmap {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default().with_machine_count(2),
            output_detail: HeadlessAppOutputDetail::SummaryOnly,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            bitmap_output_file_path: "C:\\captures\\linked-session.bmp".to_owned(),
        }
    );
}

#[test]
fn parse_accepts_requesting_html_and_bitmap_exports_in_the_same_run() {
    let command = HeadlessAppCommand::parse(&[
        "gba-linked-run".to_owned(),
        "--render-html-file".to_owned(),
        "C:\\captures\\linked-session.html".to_owned(),
        "--render-bitmap-file".to_owned(),
        "C:\\captures\\linked-session.bmp".to_owned(),
    ])
    .unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RenderGbaLinkedSessionArtifacts {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default(),
            output_detail: HeadlessAppOutputDetail::SummaryOnly,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            html_viewer_output_file_path: "C:\\captures\\linked-session.html".to_owned(),
            open_html_viewer_after_render: false,
            bitmap_output_file_path: "C:\\captures\\linked-session.bmp".to_owned(),
        }
    );
}

#[test]
fn parse_rejects_requesting_html_viewer_open_without_an_html_export() {
    let error = HeadlessAppCommand::parse(&["gba-linked-run".to_owned(), "--open-html-viewer".to_owned()]).unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected --render-html-file PATH when --open-html-viewer was configured"
    );
}

#[test]
fn parse_gba_linked_wait_joybus_host_work_command_accepts_media_and_bootstrap_configuration() {
    let arguments = vec![
        "gba-linked-wait-joybus-host-work".to_owned(),
        "--session-id".to_owned(),
        "13".to_owned(),
        "--joybus-host-work-batches".to_owned(),
        "2".to_owned(),
        "--bios-file".to_owned(),
        "0=C:\\roms\\gba_bios.bin".to_owned(),
        "--multiboot-ewram-file".to_owned(),
        "2=C:\\roms\\pending-host-work.mb".to_owned(),
        "--game-boy-player-joybus-bootstrap-console".to_owned(),
        "1".to_owned(),
        "--detailed-report".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_session_id(SessionId(13))
                .with_machine_count(3)
                .with_target_pending_joybus_host_work_batch_count(2),
            output_detail: HeadlessAppOutputDetail::DetailedReport,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default()
                .with_bios_file_path(0, "C:\\roms\\gba_bios.bin")
                .unwrap()
                .with_multiboot_ewram_payload_file_path(2, "C:\\roms\\pending-host-work.mb")
                .unwrap(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default()
                .with_bootstrap_target(game_boy_player_bootstrap_target(1))
                .unwrap(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        }
    );
}

#[test]
fn parse_gba_linked_wait_joybus_host_work_command_accepts_diagnostic_reports() {
    let arguments = vec![
        "gba-linked-wait-joybus-host-work".to_owned(),
        "--joybus-host-work-batches".to_owned(),
        "2".to_owned(),
        "--diagnostic-report".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default().with_target_pending_joybus_host_work_batch_count(2),
            output_detail: HeadlessAppOutputDetail::DiagnosticReport,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        }
    );
}

#[test]
fn parse_gba_linked_run_command_accepts_repo_game_library_media_flags() {
    let temporary_repository_root = create_temporary_repository_layout("repo-game-library-media-flags");
    let working_directory = temporary_repository_root.join("dolrus");
    let bios_file_path = temporary_repository_root
        .join("game_library")
        .join("gba_bios.bin");
    let cartridge_rom_file_path = temporary_repository_root
        .join("game_library")
        .join("gba")
        .join("Golden Sun.gba");

    fs::write(&cartridge_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

    let command = HeadlessAppCommand::parse_with_working_directory(
        &[
            "gba-linked-run".to_owned(),
            "--game-library-gba-bios".to_owned(),
            "0".to_owned(),
            "--game-library-gba-rom".to_owned(),
            "0=golden".to_owned(),
        ],
        &working_directory,
    )
    .unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default(),
            output_detail: HeadlessAppOutputDetail::SummaryOnly,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default()
                .with_bios_file_path(0, bios_file_path.display().to_string())
                .unwrap()
                .with_cartridge_rom_file_path(0, cartridge_rom_file_path.display().to_string())
                .unwrap(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        }
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn parse_gba_linked_run_command_defaults_repo_game_library_save_flags_to_same_writeback_path() {
    let temporary_repository_root = create_temporary_repository_layout("repo-game-library-save-flags");
    let working_directory = temporary_repository_root.join("dolrus");
    let cartridge_rom_file_path = temporary_repository_root
        .join("game_library")
        .join("gba")
        .join("Mario & Luigi - Superstar Saga (USA).gba");
    let cartridge_save_file_path = temporary_repository_root
        .join("game_library")
        .join("gba")
        .join("Mario & Luigi - Superstar Saga (USA).sav");

    fs::write(&cartridge_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    fs::write(&cartridge_save_file_path, [0xA5; 32]).unwrap();

    let command = HeadlessAppCommand::parse_with_working_directory(
        &[
            "gba-linked-run".to_owned(),
            "--game-library-gba-rom".to_owned(),
            "0=Mario & Luigi - Superstar Saga (USA)".to_owned(),
            "--game-library-gba-save".to_owned(),
            "0".to_owned(),
        ],
        &working_directory,
    )
    .unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default(),
            output_detail: HeadlessAppOutputDetail::SummaryOnly,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default()
                .with_cartridge_rom_file_path(0, cartridge_rom_file_path.display().to_string())
                .unwrap()
                .with_cartridge_save_file_path(0, cartridge_save_file_path.display().to_string())
                .unwrap(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default()
                .with_cartridge_save_output_file_path(0, cartridge_save_file_path.display().to_string())
                .unwrap(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        }
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn parse_gba_linked_run_command_keeps_explicit_cartridge_save_output_paths_over_repo_game_library_defaults() {
    let temporary_repository_root = create_temporary_repository_layout("repo-game-library-save-flags-explicit-output");
    let working_directory = temporary_repository_root.join("dolrus");
    let cartridge_rom_file_path = temporary_repository_root
        .join("game_library")
        .join("gba")
        .join("Mario & Luigi - Superstar Saga (USA).gba");
    let cartridge_save_file_path = temporary_repository_root
        .join("game_library")
        .join("gba")
        .join("Mario & Luigi - Superstar Saga (USA).sav");
    let explicit_save_output_file_path = temporary_repository_root
        .join("exports")
        .join("session-output.sav");

    fs::write(&cartridge_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    fs::write(&cartridge_save_file_path, [0xA5; 32]).unwrap();

    let command = HeadlessAppCommand::parse_with_working_directory(
        &[
            "gba-linked-run".to_owned(),
            "--game-library-gba-rom".to_owned(),
            "0=Mario & Luigi - Superstar Saga (USA)".to_owned(),
            "--game-library-gba-save".to_owned(),
            "0".to_owned(),
            "--cartridge-save-output-file".to_owned(),
            format!("0={}", explicit_save_output_file_path.display()),
        ],
        &working_directory,
    )
    .unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default(),
            output_detail: HeadlessAppOutputDetail::SummaryOnly,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default()
                .with_cartridge_rom_file_path(0, cartridge_rom_file_path.display().to_string())
                .unwrap()
                .with_cartridge_save_file_path(0, cartridge_save_file_path.display().to_string())
                .unwrap(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default()
                .with_cartridge_save_output_file_path(0, explicit_save_output_file_path.display().to_string())
                .unwrap(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        }
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn parse_repo_game_library_save_flags_require_an_initial_cartridge_rom() {
    let temporary_repository_root = create_temporary_repository_layout("repo-game-library-save-without-rom");
    let working_directory = temporary_repository_root.join("dolrus");

    let parse_error = HeadlessAppCommand::parse_with_working_directory(
        &[
            "gba-linked-run".to_owned(),
            "--game-library-gba-save".to_owned(),
            "0".to_owned(),
        ],
        &working_directory,
    )
    .unwrap_err();

    assert_eq!(
        parse_error.message(),
        "app-headless expected a cartridge ROM file for GBA console 0 before --game-library-gba-save could derive the repo game-library cartridge save path"
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn parse_gba_linked_step_batch_command_does_not_default_repo_game_library_save_writebacks_after_rom_replacement() {
    let temporary_repository_root = create_temporary_repository_layout("repo-game-library-save-step-rom-replacement");
    let working_directory = temporary_repository_root.join("dolrus");
    let initial_cartridge_rom_file_path = temporary_repository_root
        .join("game_library")
        .join("gba")
        .join("Mario & Luigi - Superstar Saga (USA).gba");
    let initial_cartridge_save_file_path = temporary_repository_root
        .join("game_library")
        .join("gba")
        .join("Mario & Luigi - Superstar Saga (USA).sav");
    let replacement_cartridge_rom_file_path = temporary_repository_root
        .join("game_library")
        .join("gba")
        .join("Golden Sun.gba");

    fs::write(&initial_cartridge_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    fs::write(&initial_cartridge_save_file_path, [0xA5; 32]).unwrap();
    fs::write(&replacement_cartridge_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

    let command = HeadlessAppCommand::parse_with_working_directory(
        &[
            "gba-linked-step-batch".to_owned(),
            "--session-steps".to_owned(),
            "1".to_owned(),
            "--game-library-gba-rom".to_owned(),
            "0=Mario & Luigi - Superstar Saga (USA)".to_owned(),
            "--game-library-gba-save".to_owned(),
            "0".to_owned(),
            "--cartridge-rom-file-step".to_owned(),
            format!("0=0={}", replacement_cartridge_rom_file_path.display()),
        ],
        &working_directory,
    )
    .unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default().with_target_session_step_count(1),
            output_detail: HeadlessAppOutputDetail::SummaryOnly,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default()
                .with_cartridge_rom_file_path(0, initial_cartridge_rom_file_path.display().to_string())
                .unwrap()
                .with_cartridge_save_file_path(0, initial_cartridge_save_file_path.display().to_string())
                .unwrap(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default()
                .with_cartridge_rom_file_path_step(0, 0, replacement_cartridge_rom_file_path.display().to_string())
                .unwrap(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        }
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn parse_repo_game_library_save_step_flags_can_derive_from_an_initial_cartridge_rom() {
    let temporary_repository_root = create_temporary_repository_layout("repo-game-library-save-step-initial-rom");
    let working_directory = temporary_repository_root.join("dolrus");
    let cartridge_rom_file_path = temporary_repository_root
        .join("game_library")
        .join("gba")
        .join("Golden Sun.gba");
    let cartridge_save_file_path = temporary_repository_root
        .join("game_library")
        .join("gba")
        .join("Golden Sun.sav");

    fs::write(&cartridge_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    fs::write(&cartridge_save_file_path, [0xA5; 32]).unwrap();

    let command = HeadlessAppCommand::parse_with_working_directory(
        &[
            "gba-linked-step-batch".to_owned(),
            "--session-steps".to_owned(),
            "1".to_owned(),
            "--game-library-gba-rom".to_owned(),
            "0=Golden Sun".to_owned(),
            "--game-library-gba-save-step".to_owned(),
            "0=0".to_owned(),
        ],
        &working_directory,
    )
    .unwrap();

    match command {
        HeadlessAppCommand::RunGbaLinkedSession { program_update_files, .. } => {
            assert_eq!(
                program_update_files,
                HeadlessGbaLinkedSessionProgramUpdateFiles::default()
                    .with_cartridge_save_file_path_step(0, 0, cartridge_save_file_path.display().to_string())
                    .unwrap()
            );
        }
        other_command => panic!("expected a linked-session run command, received {other_command:?}"),
    }

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn parse_repo_game_library_save_step_flags_can_derive_from_same_step_rom_replacements() {
    let temporary_repository_root = create_temporary_repository_layout("repo-game-library-save-step-replaced-rom");
    let working_directory = temporary_repository_root.join("dolrus");
    let cartridge_rom_file_path = temporary_repository_root
        .join("game_library")
        .join("gba")
        .join("Golden Sun.gba");
    let cartridge_save_file_path = temporary_repository_root
        .join("game_library")
        .join("gba")
        .join("Golden Sun.sav");

    fs::write(&cartridge_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    fs::write(&cartridge_save_file_path, [0xA5; 32]).unwrap();

    let command = HeadlessAppCommand::parse_with_working_directory(
        &[
            "gba-linked-step-batch".to_owned(),
            "--session-steps".to_owned(),
            "1".to_owned(),
            "--cartridge-rom-file-step".to_owned(),
            format!("0=0={}", cartridge_rom_file_path.display()),
            "--game-library-gba-save-step".to_owned(),
            "0=0".to_owned(),
        ],
        &working_directory,
    )
    .unwrap();

    match command {
        HeadlessAppCommand::RunGbaLinkedSession { program_update_files, .. } => {
            assert_eq!(
                program_update_files,
                HeadlessGbaLinkedSessionProgramUpdateFiles::default()
                    .with_cartridge_rom_file_path_step(0, 0, cartridge_rom_file_path.display().to_string())
                    .unwrap()
                    .with_cartridge_save_file_path_step(0, 0, cartridge_save_file_path.display().to_string())
                    .unwrap()
            );
        }
        other_command => panic!("expected a linked-session run command, received {other_command:?}"),
    }

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn parse_repo_game_library_save_step_flags_require_a_rom_by_that_step() {
    let temporary_repository_root = create_temporary_repository_layout("repo-game-library-save-step-without-rom");
    let working_directory = temporary_repository_root.join("dolrus");

    let parse_error = HeadlessAppCommand::parse_with_working_directory(
        &[
            "gba-linked-step-batch".to_owned(),
            "--session-steps".to_owned(),
            "1".to_owned(),
            "--game-library-gba-save-step".to_owned(),
            "0=0".to_owned(),
        ],
        &working_directory,
    )
    .unwrap_err();

    assert_eq!(
        parse_error.message(),
        "app-headless expected a cartridge ROM file for GBA console 0 before or at session step 0 before --game-library-gba-save-step could derive the repo game-library cartridge save path"
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn parse_repo_game_library_save_output_flags_can_derive_from_step_loaded_final_roms() {
    let temporary_repository_root = create_temporary_repository_layout("repo-game-library-save-output-step-rom");
    let working_directory = temporary_repository_root.join("dolrus");
    let cartridge_rom_file_path = temporary_repository_root
        .join("game_library")
        .join("gba")
        .join("Golden Sun.gba");
    let cartridge_save_file_path = temporary_repository_root
        .join("game_library")
        .join("gba")
        .join("Golden Sun.sav");

    fs::write(&cartridge_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

    let command = HeadlessAppCommand::parse_with_working_directory(
        &[
            "gba-linked-step-batch".to_owned(),
            "--session-steps".to_owned(),
            "1".to_owned(),
            "--cartridge-rom-file-step".to_owned(),
            format!("0=0={}", cartridge_rom_file_path.display()),
            "--game-library-gba-save-output".to_owned(),
            "0".to_owned(),
        ],
        &working_directory,
    )
    .unwrap();

    match command {
        HeadlessAppCommand::RunGbaLinkedSession {
            cartridge_save_writeback_files,
            ..
        } => {
            assert_eq!(
                cartridge_save_writeback_files,
                HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default()
                    .with_cartridge_save_output_file_path(0, cartridge_save_file_path.display().to_string())
                    .unwrap()
            );
        }
        other_command => panic!("expected a linked-session run command, received {other_command:?}"),
    }

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn parse_repo_game_library_save_output_step_flags_can_derive_from_an_initial_cartridge_rom() {
    let temporary_repository_root = create_temporary_repository_layout("repo-game-library-save-output-step-initial-rom");
    let working_directory = temporary_repository_root.join("dolrus");
    let cartridge_rom_file_path = temporary_repository_root
        .join("game_library")
        .join("gba")
        .join("Golden Sun.gba");
    let cartridge_save_file_path = temporary_repository_root
        .join("game_library")
        .join("gba")
        .join("Golden Sun.sav");

    fs::write(&cartridge_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

    let command = HeadlessAppCommand::parse_with_working_directory(
        &[
            "gba-linked-step-batch".to_owned(),
            "--session-steps".to_owned(),
            "1".to_owned(),
            "--game-library-gba-rom".to_owned(),
            "0=Golden Sun".to_owned(),
            "--game-library-gba-save-output-step".to_owned(),
            "0=0".to_owned(),
        ],
        &working_directory,
    )
    .unwrap();

    match command {
        HeadlessAppCommand::RunGbaLinkedSession {
            cartridge_save_writeback_script,
            ..
        } => {
            assert_eq!(
                cartridge_save_writeback_script,
                HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default()
                    .with_writeback_step(HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(
                        0,
                        0,
                        cartridge_save_file_path.display().to_string(),
                    ))
                    .unwrap()
            );
        }
        other_command => panic!("expected a linked-session run command, received {other_command:?}"),
    }

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn parse_repo_game_library_save_output_step_flags_ignore_same_step_rom_replacements() {
    let temporary_repository_root = create_temporary_repository_layout("repo-game-library-save-output-step-same-step-replacement");
    let working_directory = temporary_repository_root.join("dolrus");
    let initial_rom_file_path = temporary_repository_root
        .join("game_library")
        .join("gba")
        .join("Initial Game.gba");
    let initial_save_file_path = temporary_repository_root
        .join("game_library")
        .join("gba")
        .join("Initial Game.sav");
    let replacement_rom_file_path = temporary_repository_root
        .join("game_library")
        .join("gba")
        .join("Replacement Game.gba");

    fs::write(&initial_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
    fs::write(&replacement_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

    let command = HeadlessAppCommand::parse_with_working_directory(
        &[
            "gba-linked-step-batch".to_owned(),
            "--session-steps".to_owned(),
            "1".to_owned(),
            "--game-library-gba-rom".to_owned(),
            "0=Initial Game".to_owned(),
            "--cartridge-rom-file-step".to_owned(),
            format!("0=0={}", replacement_rom_file_path.display()),
            "--game-library-gba-save-output-step".to_owned(),
            "0=0".to_owned(),
        ],
        &working_directory,
    )
    .unwrap();

    match command {
        HeadlessAppCommand::RunGbaLinkedSession {
            program_update_files,
            cartridge_save_writeback_script,
            ..
        } => {
            assert_eq!(
                program_update_files,
                HeadlessGbaLinkedSessionProgramUpdateFiles::default()
                    .with_cartridge_rom_file_path_step(0, 0, replacement_rom_file_path.display().to_string())
                    .unwrap()
            );
            assert_eq!(
                cartridge_save_writeback_script,
                HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default()
                    .with_writeback_step(HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(
                        0,
                        0,
                        initial_save_file_path.display().to_string(),
                    ))
                    .unwrap()
            );
        }
        other_command => panic!("expected a linked-session run command, received {other_command:?}"),
    }

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn parse_repo_game_library_save_output_step_flags_require_a_rom_before_that_step() {
    let temporary_repository_root = create_temporary_repository_layout("repo-game-library-save-output-step-without-rom");
    let working_directory = temporary_repository_root.join("dolrus");
    let cartridge_rom_file_path = temporary_repository_root
        .join("game_library")
        .join("gba")
        .join("Golden Sun.gba");

    fs::write(&cartridge_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

    let parse_error = HeadlessAppCommand::parse_with_working_directory(
        &[
            "gba-linked-step-batch".to_owned(),
            "--session-steps".to_owned(),
            "1".to_owned(),
            "--cartridge-rom-file-step".to_owned(),
            format!("0=0={}", cartridge_rom_file_path.display()),
            "--game-library-gba-save-output-step".to_owned(),
            "0=0".to_owned(),
        ],
        &working_directory,
    )
    .unwrap_err();

    assert_eq!(
        parse_error.message(),
        "app-headless expected a cartridge ROM file for GBA console 0 before session step 0 before --game-library-gba-save-output-step could derive the repo game-library cartridge save output path"
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn parse_repo_game_library_media_flags_reject_ambiguous_rom_queries() {
    let temporary_repository_root = create_temporary_repository_layout("repo-game-library-ambiguous-query");
    let working_directory = temporary_repository_root.join("dolrus");
    let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");

    fs::write(
        gba_game_library_directory.join("Boktai - The Sun is in Your Hand (U).gba"),
        [0xEA, 0x00, 0x00, 0x00],
    )
    .unwrap();
    fs::write(gba_game_library_directory.join("Boktai 2 - Solar Boy Django (U).gba"), [0xEA, 0x00, 0x00, 0x00]).unwrap();

    let parse_error = HeadlessAppCommand::parse_with_working_directory(
        &[
            "gba-linked-run".to_owned(),
            "--game-library-gba-rom".to_owned(),
            "0=boktai".to_owned(),
        ],
        &working_directory,
    )
    .unwrap_err();

    assert_eq!(
        parse_error.message(),
        "app-headless found multiple repo game-library GBA cartridge ROM matches for GBA console 0 from query 'boktai': 'Boktai - The Sun is in Your Hand (U).gba', 'Boktai 2 - Solar Boy Django (U).gba'"
    );

    fs::remove_dir_all(&temporary_repository_root).unwrap();
}

#[test]
fn parse_help_flag_returns_help_requested() {
    let arguments = vec!["--help".to_owned()];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    assert_eq!(command, HeadlessAppCommand::HelpRequested);
}

#[test]
fn parse_rejects_unknown_options() {
    let arguments = vec!["--unknown-option".to_owned()];

    let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

    assert_eq!(error.message(), "app-headless does not recognize option '--unknown-option'");
}

#[test]
fn parse_rejects_session_steps_without_the_step_batch_command() {
    let arguments = vec!["--session-steps".to_owned(), "2".to_owned()];

    let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

    assert_eq!(error.message(), "app-headless does not recognize option '--session-steps'");
}

#[test]
fn parse_gba_linked_wait_joybus_host_work_rejects_step_scoped_flags() {
    let arguments = vec![
        "gba-linked-wait-joybus-host-work".to_owned(),
        "--joybus-packet-step".to_owned(),
        "0=0=0x00".to_owned(),
    ];

    let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

    assert_eq!(error.message(), "app-headless does not recognize option '--joybus-packet-step'");
}

#[test]
fn parse_gba_linked_run_command_accepts_per_console_media_files() {
    let arguments = vec![
        "gba-linked-run".to_owned(),
        "--completed-frame-publications".to_owned(),
        "0".to_owned(),
        "--bios-file".to_owned(),
        "0=C:\\roms\\gba_bios.bin".to_owned(),
        "--cartridge-rom-file".to_owned(),
        "1=C:\\roms\\game.gba".to_owned(),
        "--cartridge-save-file".to_owned(),
        "1=C:\\roms\\game.sav".to_owned(),
        "--cartridge-save-output-file".to_owned(),
        "1=C:\\roms\\game-output.sav".to_owned(),
        "--multiboot-ewram-file".to_owned(),
        "2=C:\\roms\\payload.mb".to_owned(),
        "--detailed-report".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_machine_count(3)
                .with_target_completed_frame_publication_count(0),
            output_detail: HeadlessAppOutputDetail::DetailedReport,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default()
                .with_bios_file_path(0, "C:\\roms\\gba_bios.bin")
                .unwrap()
                .with_cartridge_rom_file_path(1, "C:\\roms\\game.gba")
                .unwrap()
                .with_cartridge_save_file_path(1, "C:\\roms\\game.sav")
                .unwrap()
                .with_multiboot_ewram_payload_file_path(2, "C:\\roms\\payload.mb")
                .unwrap(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default()
                .with_cartridge_save_output_file_path(1, "C:\\roms\\game-output.sav")
                .unwrap(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        }
    );
}

#[test]
fn parse_gba_linked_run_command_accepts_repeatable_e_reader_scan_card_files() {
    let arguments = vec![
        "gba-linked-run".to_owned(),
        "--completed-frame-publications".to_owned(),
        "0".to_owned(),
        "--cartridge-rom-file".to_owned(),
        "0=C:\\roms\\ereader.gba".to_owned(),
        "--e-reader-scan-card-file".to_owned(),
        "0=C:\\roms\\card-0.raw".to_owned(),
        "--e-reader-scan-card-file".to_owned(),
        "0=C:\\roms\\card-1.raw".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default().with_target_completed_frame_publication_count(0),
            output_detail: HeadlessAppOutputDetail::SummaryOnly,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default()
                .with_cartridge_rom_file_path(0, "C:\\roms\\ereader.gba")
                .unwrap()
                .with_e_reader_scan_card_file_path(0, "C:\\roms\\card-0.raw")
                .unwrap()
                .with_e_reader_scan_card_file_path(0, "C:\\roms\\card-1.raw")
                .unwrap(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        }
    );
}

#[test]
fn parse_allows_sparse_media_file_configurations() {
    let arguments = vec![
        "gba-linked-run".to_owned(),
        "--cartridge-rom-file".to_owned(),
        "1=C:\\roms\\game.gba".to_owned(),
    ];

    assert_eq!(
        HeadlessAppCommand::parse(&arguments).unwrap(),
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default().with_machine_count(2),
            output_detail: HeadlessAppOutputDetail::SummaryOnly,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default()
                .with_cartridge_rom_file_path(1, "C:\\roms\\game.gba")
                .unwrap(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        }
    );
}

#[test]
fn parse_rejects_cartridge_save_files_without_matching_cartridge_rom_files() {
    let arguments = vec![
        "gba-linked-run".to_owned(),
        "--cartridge-save-file".to_owned(),
        "0=C:\\roms\\game.sav".to_owned(),
    ];

    let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected a cartridge ROM file for GBA console 0 when a cartridge save file was configured"
    );
}

#[test]
fn parse_rejects_e_reader_scan_card_files_without_matching_cartridge_rom_files() {
    let arguments = vec![
        "gba-linked-run".to_owned(),
        "--e-reader-scan-card-file".to_owned(),
        "0=C:\\roms\\card.raw".to_owned(),
    ];

    let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected a cartridge ROM file for GBA console 0 when an e-reader scan card file was configured"
    );
}

#[test]
fn parse_rejects_cartridge_save_output_files_without_matching_cartridge_rom_files() {
    let arguments = vec![
        "gba-linked-run".to_owned(),
        "--cartridge-save-output-file".to_owned(),
        "0=C:\\roms\\game-output.sav".to_owned(),
    ];

    let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected the final configured program for GBA console 0 to include a cartridge ROM when a cartridge save output file was configured"
    );
}

#[test]
fn parse_accepts_cartridge_save_output_files_for_step_loaded_cartridges() {
    let arguments = vec![
        "gba-linked-step-batch".to_owned(),
        "--session-steps".to_owned(),
        "1".to_owned(),
        "--cartridge-rom-file-step".to_owned(),
        "0=0=C:\\roms\\game.gba".to_owned(),
        "--cartridge-save-output-file".to_owned(),
        "0=C:\\roms\\game-output.sav".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default().with_target_session_step_count(1),
            output_detail: HeadlessAppOutputDetail::SummaryOnly,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default()
                .with_cartridge_rom_file_path_step(0, 0, "C:\\roms\\game.gba")
                .unwrap(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default()
                .with_cartridge_save_output_file_path(0, "C:\\roms\\game-output.sav")
                .unwrap(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        }
    );
}

#[test]
fn parse_rejects_cartridge_save_output_files_when_final_program_update_removes_the_cartridge() {
    let arguments = vec![
        "gba-linked-step-batch".to_owned(),
        "--session-steps".to_owned(),
        "2".to_owned(),
        "--cartridge-rom-file".to_owned(),
        "0=C:\\roms\\game.gba".to_owned(),
        "--clear-program-step".to_owned(),
        "0=1".to_owned(),
        "--cartridge-save-output-file".to_owned(),
        "0=C:\\roms\\game-output.sav".to_owned(),
    ];

    let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected the final configured program for GBA console 0 to include a cartridge ROM when a cartridge save output file was configured"
    );
}

#[test]
fn parse_rejects_explicit_gba_count_that_is_too_small_for_media_flags() {
    let arguments = vec![
        "gba-linked-run".to_owned(),
        "--gba-count".to_owned(),
        "1".to_owned(),
        "--cartridge-rom-file".to_owned(),
        "1=C:\\roms\\game.gba".to_owned(),
    ];

    let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected --gba-count to be at least 2 because owner configuration targeted GBA console 1"
    );
}

#[test]
fn parse_rejects_explicit_gba_count_that_is_too_small_for_cartridge_save_output_flags() {
    let arguments = vec![
        "gba-linked-run".to_owned(),
        "--gba-count".to_owned(),
        "1".to_owned(),
        "--cartridge-rom-file".to_owned(),
        "1=C:\\roms\\game.gba".to_owned(),
        "--cartridge-save-output-file".to_owned(),
        "2=C:\\roms\\game-output.sav".to_owned(),
    ];

    let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected --gba-count to be at least 3 because owner configuration targeted GBA console 2"
    );
}

#[test]
fn parse_gba_linked_step_batch_command_accepts_pressed_key_steps() {
    let arguments = vec![
        "gba-linked-step-batch".to_owned(),
        "--session-steps".to_owned(),
        "2".to_owned(),
        "--pressed-keys-step".to_owned(),
        "0=0=0x0001".to_owned(),
        "--pressed-keys-step".to_owned(),
        "1=1=2".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_machine_count(2)
                .with_target_session_step_count(2),
            output_detail: HeadlessAppOutputDetail::SummaryOnly,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default()
                .with_pressed_keys_step(0, 0, 0x0001)
                .unwrap()
                .with_pressed_keys_step(1, 1, 0x0002)
                .unwrap(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        }
    );
}

#[test]
fn parse_gba_linked_step_batch_command_accepts_named_pressed_key_steps() {
    let arguments = vec![
        "gba-linked-step-batch".to_owned(),
        "--session-steps".to_owned(),
        "2".to_owned(),
        "--pressed-keys-step".to_owned(),
        "0=0=A+START".to_owned(),
        "--pressed-keys-step".to_owned(),
        "1=1=left|up".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_machine_count(2)
                .with_target_session_step_count(2),
            output_detail: HeadlessAppOutputDetail::SummaryOnly,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default()
                .with_pressed_keys_step(0, 0, 0x0009)
                .unwrap()
                .with_pressed_keys_step(1, 1, 0x0060)
                .unwrap(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        }
    );
}

#[test]
fn parse_rejects_pressed_key_masks_outside_the_gba_keypad_range() {
    let error = HeadlessAppCommand::parse(&[
        "gba-linked-step-batch".to_owned(),
        "--session-steps".to_owned(),
        "1".to_owned(),
        "--pressed-keys-step".to_owned(),
        "0=0=0x0400".to_owned(),
    ])
    .unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected pressed-key step mask '0x0400' after --pressed-keys-step to stay within the 10 GBA keypad bits (0x03FF)"
    );
}

#[test]
fn parse_rejects_explicit_gba_count_that_is_too_small_for_input_script_flags() {
    let arguments = vec![
        "gba-linked-run".to_owned(),
        "--gba-count".to_owned(),
        "1".to_owned(),
        "--pressed-keys-step".to_owned(),
        "2=0=0x0001".to_owned(),
    ];

    let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected --gba-count to be at least 3 because owner configuration targeted GBA console 2"
    );
}

#[test]
fn parse_gba_linked_run_command_accepts_joybus_bootstrap_consoles() {
    let arguments = vec![
        "gba-linked-run".to_owned(),
        "--completed-frame-publications".to_owned(),
        "0".to_owned(),
        "--game-boy-player-joybus-bootstrap-console".to_owned(),
        "1".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_machine_count(2)
                .with_target_completed_frame_publication_count(0),
            output_detail: HeadlessAppOutputDetail::SummaryOnly,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default()
                .with_bootstrap_target(game_boy_player_bootstrap_target(1))
                .unwrap(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        }
    );
}

#[test]
fn parse_rejects_explicit_gba_count_that_is_too_small_for_joybus_bootstrap_flags() {
    let arguments = vec![
        "gba-linked-run".to_owned(),
        "--gba-count".to_owned(),
        "1".to_owned(),
        "--game-boy-player-joybus-bootstrap-console".to_owned(),
        "2".to_owned(),
    ];

    let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected --gba-count to be at least 3 because owner configuration targeted GBA console 2"
    );
}

#[test]
fn parse_rejects_joybus_bootstrap_consoles_that_also_have_explicit_media() {
    let arguments = vec![
        "gba-linked-run".to_owned(),
        "--multiboot-ewram-file".to_owned(),
        "0=C:\\roms\\payload.mb".to_owned(),
        "--game-boy-player-joybus-bootstrap-console".to_owned(),
        "0".to_owned(),
    ];

    let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless cannot combine --game-boy-player-joybus-bootstrap-console for GBA console 0 with explicit program media for that console"
    );
}

#[test]
fn parse_gba_linked_step_batch_command_accepts_joybus_host_transfer_steps() {
    let arguments = vec![
        "gba-linked-step-batch".to_owned(),
        "--session-steps".to_owned(),
        "2".to_owned(),
        "--joybus-host-transfer-step".to_owned(),
        "0=0=0x0000=0x0000=0x11223344".to_owned(),
        "--joybus-host-transfer-step".to_owned(),
        "1=1=0x0040=0x0030=0x55667788".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_machine_count(2)
                .with_target_session_step_count(2),
            output_detail: HeadlessAppOutputDetail::SummaryOnly,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
                .with_host_transfer_step(game_boy_player_host_transfer_step(0, 0, 0x0000, 0x0000, 0x1122_3344))
                .unwrap()
                .with_host_transfer_step(game_boy_player_host_transfer_step(1, 1, 0x0040, 0x0030, 0x5566_7788))
                .unwrap(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        }
    );
}

#[test]
fn parse_gba_linked_step_batch_command_accepts_joybus_mode_steps() {
    let arguments = vec![
        "gba-linked-step-batch".to_owned(),
        "--session-steps".to_owned(),
        "2".to_owned(),
        "--joybus-mode-step".to_owned(),
        "0=0=0x0040=0x0030".to_owned(),
        "--joybus-mode-step".to_owned(),
        "1=1=0x0000=0x0008".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_machine_count(2)
                .with_target_session_step_count(2),
            output_detail: HeadlessAppOutputDetail::SummaryOnly,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default()
                .with_mode_step(game_boy_player_mode_step(0, 0, 0x0040, 0x0030))
                .unwrap()
                .with_mode_step(game_boy_player_mode_step(1, 1, 0x0000, 0x0008))
                .unwrap(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        }
    );
}

#[test]
fn parse_rejects_explicit_gba_count_that_is_too_small_for_joybus_mode_flags() {
    let arguments = vec![
        "gba-linked-run".to_owned(),
        "--gba-count".to_owned(),
        "1".to_owned(),
        "--joybus-mode-step".to_owned(),
        "2=0=0x0040=0x0030".to_owned(),
    ];

    let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected --gba-count to be at least 3 because owner configuration targeted GBA console 2"
    );
}

#[test]
fn parse_rejects_explicit_gba_count_that_is_too_small_for_joybus_host_transfer_flags() {
    let arguments = vec![
        "gba-linked-run".to_owned(),
        "--gba-count".to_owned(),
        "1".to_owned(),
        "--joybus-host-transfer-step".to_owned(),
        "2=0=0x0000=0x0000=0x11223344".to_owned(),
    ];

    let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected --gba-count to be at least 3 because owner configuration targeted GBA console 2"
    );
}

#[test]
fn parse_gba_linked_step_batch_command_accepts_joybus_packet_steps() {
    let arguments = vec![
        "gba-linked-step-batch".to_owned(),
        "--session-steps".to_owned(),
        "2".to_owned(),
        "--joybus-packet-step".to_owned(),
        "0=0=0x15AABBCCDD".to_owned(),
        "--joybus-packet-step".to_owned(),
        "1=1=0x00".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_machine_count(2)
                .with_target_session_step_count(2),
            output_detail: HeadlessAppOutputDetail::SummaryOnly,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default()
                .with_packet_step(game_boy_player_packet_step(
                    0,
                    0,
                    GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0xDDCC_BBAA },
                ))
                .unwrap()
                .with_packet_step(game_boy_player_packet_step(1, 1, GbaGameBoyPlayerJoybusCommand::Poll))
                .unwrap(),
        }
    );
}

#[test]
fn parse_rejects_invalid_joybus_packet_steps() {
    let arguments = vec![
        "gba-linked-run".to_owned(),
        "--joybus-packet-step".to_owned(),
        "0=0=0x15AA".to_owned(),
    ];

    let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

    assert_eq!(error.message(), "game boy player receive packets must contain 5 bytes, but 2 were provided");
}

#[test]
fn parse_rejects_explicit_gba_count_that_is_too_small_for_joybus_packet_flags() {
    let arguments = vec![
        "gba-linked-run".to_owned(),
        "--gba-count".to_owned(),
        "1".to_owned(),
        "--joybus-packet-step".to_owned(),
        "2=0=0x00".to_owned(),
    ];

    let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected --gba-count to be at least 3 because owner configuration targeted GBA console 2"
    );
}

#[test]
fn parse_gba_linked_step_batch_command_accepts_program_update_steps() {
    let arguments = vec![
        "gba-linked-step-batch".to_owned(),
        "--session-steps".to_owned(),
        "2".to_owned(),
        "--multiboot-ewram-file-step".to_owned(),
        "0=0=C:\\roms\\payload.mb".to_owned(),
        "--clear-program-step".to_owned(),
        "1=1".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_machine_count(2)
                .with_target_session_step_count(2),
            output_detail: HeadlessAppOutputDetail::SummaryOnly,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default()
                .with_multiboot_ewram_payload_file_path_step(0, 0, "C:\\roms\\payload.mb")
                .unwrap()
                .with_clear_program_step(1, 1)
                .unwrap(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        }
    );
}

#[test]
fn parse_gba_linked_step_batch_command_accepts_cartridge_sensor_steps() {
    let arguments = vec![
        "gba-linked-step-batch".to_owned(),
        "--session-steps".to_owned(),
        "2".to_owned(),
        "--cartridge-rom-file".to_owned(),
        "0=C:\\roms\\boktai.gba".to_owned(),
        "--cartridge-rom-file".to_owned(),
        "1=C:\\roms\\tilt.gba".to_owned(),
        "--light-sensor-step".to_owned(),
        "0=0=3".to_owned(),
        "--gyro-sensor-step".to_owned(),
        "0=0=0x0ABC".to_owned(),
        "--tilt-sensor-step".to_owned(),
        "1=1=0x0345=0x0678".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_machine_count(2)
                .with_target_session_step_count(2),
            output_detail: HeadlessAppOutputDetail::SummaryOnly,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default()
                .with_cartridge_rom_file_path(0, "C:\\roms\\boktai.gba")
                .unwrap()
                .with_cartridge_rom_file_path(1, "C:\\roms\\tilt.gba")
                .unwrap(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default()
                .with_light_sensor_luminance_level_step(0, 0, 3)
                .unwrap()
                .with_gyro_sensor_sample_step(0, 0, 0x0ABC)
                .unwrap()
                .with_tilt_sensor_sample_levels_step(1, 1, 0x0345, 0x0678)
                .unwrap(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        }
    );
}

#[test]
fn parse_gba_linked_step_batch_command_accepts_e_reader_hardware_steps() {
    let arguments = vec![
        "gba-linked-step-batch".to_owned(),
        "--session-steps".to_owned(),
        "2".to_owned(),
        "--cartridge-rom-file".to_owned(),
        "0=C:\\roms\\ereader.gba".to_owned(),
        "--e-reader-scan-enabled-step".to_owned(),
        "0=0=1".to_owned(),
        "--e-reader-scan-height-step".to_owned(),
        "0=0=14".to_owned(),
        "--e-reader-scan-advance-step".to_owned(),
        "0=1".to_owned(),
        "--e-reader-reset-step".to_owned(),
        "0=1".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default().with_target_session_step_count(2),
            output_detail: HeadlessAppOutputDetail::SummaryOnly,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default()
                .with_cartridge_rom_file_path(0, "C:\\roms\\ereader.gba")
                .unwrap(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default()
                .with_e_reader_scan_enabled_step(0, 0, true)
                .unwrap()
                .with_e_reader_scan_height_step(0, 0, 14)
                .unwrap()
                .with_e_reader_scan_advance_step(0, 1)
                .unwrap()
                .with_e_reader_reset_step(0, 1)
                .unwrap(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        }
    );
}

#[test]
fn parse_rejects_invalid_e_reader_scan_enabled_step_values() {
    let error = HeadlessAppCommand::parse(&[
        "gba-linked-step-batch".to_owned(),
        "--e-reader-scan-enabled-step".to_owned(),
        "0=0=2".to_owned(),
    ])
    .unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected --e-reader-scan-enabled-step to use 0 or 1 for the enabled state, but received 2"
    );
}

#[test]
fn parse_accepts_cartridge_sensor_steps_when_the_console_starts_with_a_cartridge_rom() {
    let arguments = vec![
        "gba-linked-step-batch".to_owned(),
        "--session-steps".to_owned(),
        "1".to_owned(),
        "--cartridge-rom-file".to_owned(),
        "0=C:\\roms\\boktai.gba".to_owned(),
        "--light-sensor-step".to_owned(),
        "0=0=3".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    match command {
        HeadlessAppCommand::RunGbaLinkedSession {
            program_load_files,
            program_update_files,
            ..
        } => {
            assert!(program_load_files.has_cartridge_rom_file_for_console(0));
            assert_eq!(program_update_files.highest_configured_console_index(), Some(0));
        }
        other_command => panic!("expected a linked-session run command, received {other_command:?}"),
    }
}

#[test]
fn parse_rejects_cartridge_sensor_steps_without_loaded_cartridges() {
    let arguments = vec![
        "gba-linked-step-batch".to_owned(),
        "--session-steps".to_owned(),
        "1".to_owned(),
        "--light-sensor-step".to_owned(),
        "0=0=3".to_owned(),
    ];

    let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected GBA console 0 to already have a cartridge ROM before session step 0 when a cartridge hardware update was configured without a same-step cartridge ROM replacement"
    );
}

#[test]
fn parse_rejects_same_step_program_load_files_combined_with_sensor_steps() {
    let arguments = vec![
        "gba-linked-step-batch".to_owned(),
        "--session-steps".to_owned(),
        "1".to_owned(),
        "--cartridge-rom-file-step".to_owned(),
        "0=0=C:\\roms\\boktai.gba".to_owned(),
        "--light-sensor-step".to_owned(),
        "0=0=3".to_owned(),
    ];

    let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless cannot combine cartridge hardware update flags with same-step program load files for GBA console 0 at session step 0"
    );
}

#[test]
fn parse_gba_linked_step_batch_command_accepts_repeatable_e_reader_scan_card_file_steps() {
    let arguments = vec![
        "gba-linked-step-batch".to_owned(),
        "--session-steps".to_owned(),
        "1".to_owned(),
        "--cartridge-rom-file-step".to_owned(),
        "0=0=C:\\roms\\ereader.gba".to_owned(),
        "--e-reader-scan-card-file-step".to_owned(),
        "0=0=C:\\roms\\card-0.raw".to_owned(),
        "--e-reader-scan-card-file-step".to_owned(),
        "0=0=C:\\roms\\card-1.raw".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    assert_eq!(
        command,
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration: HeadlessGbaLinkedSessionRunConfiguration::default().with_target_session_step_count(1),
            output_detail: HeadlessAppOutputDetail::SummaryOnly,
            program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default()
                .with_cartridge_rom_file_path_step(0, 0, "C:\\roms\\ereader.gba")
                .unwrap()
                .with_e_reader_scan_card_file_path_step(0, 0, "C:\\roms\\card-0.raw")
                .unwrap()
                .with_e_reader_scan_card_file_path_step(0, 0, "C:\\roms\\card-1.raw")
                .unwrap(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        }
    );
}

#[test]
fn parse_accepts_program_update_save_steps_when_the_console_starts_with_a_cartridge_rom() {
    let arguments = vec![
        "gba-linked-step-batch".to_owned(),
        "--session-steps".to_owned(),
        "1".to_owned(),
        "--cartridge-rom-file".to_owned(),
        "0=C:\\roms\\game.gba".to_owned(),
        "--cartridge-save-file-step".to_owned(),
        "0=0=C:\\roms\\game.sav".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    match command {
        HeadlessAppCommand::RunGbaLinkedSession {
            program_load_files,
            program_update_files,
            ..
        } => {
            assert!(program_load_files.has_cartridge_rom_file_for_console(0));
            assert_eq!(program_update_files.highest_configured_console_index(), Some(0));
        }
        other_command => panic!("expected a linked-session run command, received {other_command:?}"),
    }
}

#[test]
fn parse_rejects_program_update_save_steps_without_loaded_cartridges() {
    let arguments = vec![
        "gba-linked-step-batch".to_owned(),
        "--session-steps".to_owned(),
        "1".to_owned(),
        "--cartridge-save-file-step".to_owned(),
        "0=0=C:\\roms\\game.sav".to_owned(),
    ];

    let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected GBA console 0 to already have a cartridge ROM before session step 0 when a cartridge save file was configured without a same-step cartridge ROM replacement"
    );
}

#[test]
fn parse_accepts_e_reader_scan_card_file_steps_when_the_console_starts_with_a_cartridge_rom() {
    let arguments = vec![
        "gba-linked-step-batch".to_owned(),
        "--session-steps".to_owned(),
        "1".to_owned(),
        "--cartridge-rom-file".to_owned(),
        "0=C:\\roms\\ereader.gba".to_owned(),
        "--e-reader-scan-card-file-step".to_owned(),
        "0=0=C:\\roms\\card.raw".to_owned(),
    ];

    let command = HeadlessAppCommand::parse(&arguments).unwrap();

    match command {
        HeadlessAppCommand::RunGbaLinkedSession {
            program_load_files,
            program_update_files,
            ..
        } => {
            assert!(program_load_files.has_cartridge_rom_file_for_console(0));
            assert_eq!(program_update_files.highest_configured_console_index(), Some(0));
        }
        other_command => panic!("expected a linked-session run command, received {other_command:?}"),
    }
}

#[test]
fn parse_rejects_e_reader_scan_card_file_steps_without_loaded_cartridges() {
    let arguments = vec![
        "gba-linked-step-batch".to_owned(),
        "--session-steps".to_owned(),
        "1".to_owned(),
        "--e-reader-scan-card-file-step".to_owned(),
        "0=0=C:\\roms\\card.raw".to_owned(),
    ];

    let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected GBA console 0 to already have a cartridge ROM before session step 0 when an e-reader scan card file was configured without a same-step cartridge ROM replacement"
    );
}

#[test]
fn parse_rejects_explicit_gba_count_that_is_too_small_for_program_update_flags() {
    let arguments = vec![
        "gba-linked-run".to_owned(),
        "--gba-count".to_owned(),
        "1".to_owned(),
        "--clear-program-step".to_owned(),
        "2=0".to_owned(),
    ];

    let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected --gba-count to be at least 3 because owner configuration targeted GBA console 2"
    );
}

#[test]
fn parse_rejects_explicit_gba_count_that_is_too_small_for_cartridge_sensor_flags() {
    let arguments = vec![
        "gba-linked-run".to_owned(),
        "--gba-count".to_owned(),
        "1".to_owned(),
        "--tilt-sensor-step".to_owned(),
        "2=0=0x0345=0x0678".to_owned(),
    ];

    let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

    assert_eq!(
        error.message(),
        "app-headless expected --gba-count to be at least 3 because owner configuration targeted GBA console 2"
    );
}

fn game_boy_player_packet_step(
    console_index: usize,
    session_step_index: usize,
    command: GbaGameBoyPlayerJoybusCommand,
) -> crate::headless_gba_linked_session_joybus_packet_script::HeadlessGbaLinkedSessionJoybusPacketStep {
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep::new(console_index, session_step_index, command).into()
}

fn game_boy_player_mode_step(
    console_index: usize,
    session_step_index: usize,
    joybus_control: u16,
    joybus_status: u16,
) -> crate::headless_gba_linked_session_joybus_mode_script::HeadlessGbaLinkedSessionJoybusModeStep {
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep::new(console_index, session_step_index, joybus_control, joybus_status).into()
}

fn game_boy_player_host_transfer_step(
    console_index: usize,
    session_step_index: usize,
    joybus_control: u16,
    joybus_status: u16,
    joybus_transmit_data: u32,
) -> crate::headless_gba_linked_session_joybus_host_transfer_script::HeadlessGbaLinkedSessionJoybusHostTransferStep {
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep::new(console_index, session_step_index, joybus_control, joybus_status, joybus_transmit_data)
        .into()
}

fn game_boy_player_bootstrap_target(
    console_index: usize
) -> crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrapTarget {
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusBootstrapTarget::new(console_index).into()
}

fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
    let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let temporary_repository_root = std::env::temp_dir().join(format!("dolrus-app-headless-command-{test_name}-{}-{unique_suffix}", std::process::id()));

    if temporary_repository_root.exists() {
        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    create_directory(temporary_repository_root.join("dolrus"));
    create_directory(temporary_repository_root.join("game_library").join("gba"));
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

fn create_directory(directory_path: impl AsRef<Path>) {
    fs::create_dir_all(directory_path).unwrap();
}
