mod headless_app_command;
mod headless_gba_linked_session_applied_input_update;
mod headless_gba_linked_session_applied_joybus_host_transfer_update;
mod headless_gba_linked_session_applied_joybus_mode_update;
mod headless_gba_linked_session_applied_joybus_packet_update;
mod headless_gba_linked_session_applied_program_update;
mod headless_gba_linked_session_cartridge_save_writeback_capture;
mod headless_gba_linked_session_cartridge_save_writeback_files;
mod headless_gba_linked_session_cartridge_save_writeback_script;
mod headless_gba_linked_session_driver;
mod headless_gba_linked_session_driver_reporting;
mod headless_gba_linked_session_frame_output_formatter;
mod headless_gba_linked_session_input_output_formatter;
mod headless_gba_linked_session_input_script;
mod headless_gba_linked_session_joybus_bootstrap;
mod headless_gba_linked_session_joybus_host_transfer_script;
mod headless_gba_linked_session_joybus_mode_script;
mod headless_gba_linked_session_joybus_output_formatter;
mod headless_gba_linked_session_joybus_packet_script;
mod headless_gba_linked_session_joybus_step_execution;
mod headless_gba_linked_session_machine_media_collection;
mod headless_gba_linked_session_machine_media_snapshot;
mod headless_gba_linked_session_machine_program_update_files;
mod headless_gba_linked_session_media_owner_step_walk;
mod headless_gba_linked_session_media_step_execution;
mod headless_gba_linked_session_media_timeline_validation;
mod headless_gba_linked_session_output_formatter;
mod headless_gba_linked_session_owner_step_results;
mod headless_gba_linked_session_owner_step_updates;
mod headless_gba_linked_session_program_load_files;
mod headless_gba_linked_session_program_media_output_formatter;
mod headless_gba_linked_session_program_media_provenance;
mod headless_gba_linked_session_program_update_execution;
mod headless_gba_linked_session_program_update_files;
mod headless_gba_linked_session_program_update_script;
mod headless_gba_linked_session_run_execution;
mod headless_gba_linked_session_run_outcome;
mod headless_gba_linked_session_run_summary_view;
mod headless_gba_linked_session_runner;
mod headless_gba_linked_session_session_step_view;
#[cfg(test)]
mod headless_gba_test_media;

use common_errors::DolrusError;
use common_logging::initialize_logging;

use crate::headless_app_command::{HeadlessAppCommand, HeadlessAppOutputDetail};
use crate::headless_gba_linked_session_cartridge_save_writeback_files::{
    HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles, HeadlessGbaLinkedSessionCartridgeSaveWritebackReport,
};
use crate::headless_gba_linked_session_cartridge_save_writeback_script::HeadlessGbaLinkedSessionCartridgeSaveWritebackScript;
use crate::headless_gba_linked_session_input_script::HeadlessGbaLinkedSessionInputScript;
use crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrap;
use crate::headless_gba_linked_session_joybus_host_transfer_script::HeadlessGbaLinkedSessionJoybusHostTransferScript;
use crate::headless_gba_linked_session_joybus_mode_script::HeadlessGbaLinkedSessionJoybusModeScript;
use crate::headless_gba_linked_session_joybus_packet_script::HeadlessGbaLinkedSessionJoybusPacketScript;
use crate::headless_gba_linked_session_media_timeline_validation::validate_configured_media_timeline;
use crate::headless_gba_linked_session_output_formatter::format_gba_linked_session_run_output;
use crate::headless_gba_linked_session_program_load_files::HeadlessGbaLinkedSessionProgramLoadFiles;
use crate::headless_gba_linked_session_program_update_files::HeadlessGbaLinkedSessionProgramUpdateFiles;
use crate::headless_gba_linked_session_runner::{
    HeadlessGbaLinkedSessionRunConfiguration, run_gba_linked_session_on_emulation_thread,
    run_gba_linked_session_on_emulation_thread_with_owner_configuration_and_program_updates, run_gba_linked_session_program_load_requests_on_emulation_thread,
    run_gba_linked_session_program_load_requests_on_emulation_thread_with_owner_configuration_and_program_updates,
};

fn main() {
    let _logging_was_initialized = initialize_logging();

    match run_headless_app() {
        Ok(Some(summary_line)) => println!("{summary_line}"),
        Ok(None) => {}
        Err(error) => {
            eprintln!("Dolrus headless run failed: {error}");
            std::process::exit(1);
        }
    }
}

fn run_headless_app() -> Result<Option<String>, DolrusError> {
    run_headless_app_with_arguments(&std::env::args().skip(1).collect::<Vec<_>>())
}

fn run_headless_app_with_arguments(arguments: &[String]) -> Result<Option<String>, DolrusError> {
    match HeadlessAppCommand::parse(arguments)? {
        HeadlessAppCommand::HelpRequested => {
            println!("{}", HeadlessAppCommand::help_text());
            Ok(None)
        }
        HeadlessAppCommand::RunGbaLinkedSession {
            configuration,
            output_detail,
            program_load_files,
            program_update_files,
            cartridge_save_writeback_files,
            cartridge_save_writeback_script,
            input_script,
            joybus_bootstrap,
            joybus_mode_script,
            joybus_host_transfer_script,
            joybus_packet_script,
        } => run_gba_linked_session_command(
            configuration,
            output_detail,
            &program_load_files,
            &program_update_files,
            &cartridge_save_writeback_files,
            &cartridge_save_writeback_script,
            &input_script,
            &joybus_bootstrap,
            &joybus_mode_script,
            &joybus_host_transfer_script,
            &joybus_packet_script,
        ),
    }
}

fn run_gba_linked_session_command(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    output_detail: HeadlessAppOutputDetail,
    program_load_files: &HeadlessGbaLinkedSessionProgramLoadFiles,
    program_update_files: &HeadlessGbaLinkedSessionProgramUpdateFiles,
    cartridge_save_writeback_files: &HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles,
    cartridge_save_writeback_script: &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    input_script: &HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: &HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_mode_script: &HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: &HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: &HeadlessGbaLinkedSessionJoybusPacketScript,
) -> Result<Option<String>, DolrusError> {
    let run_mode = configuration.run_mode();
    let program_update_script = program_update_files.load_program_update_script(configuration.machine_count())?;
    let owned_program_load_requests = program_load_files.load_program_request_slots(configuration.machine_count())?;
    validate_configured_media_timeline(
        configuration.elapsed_cycles_per_step(),
        configuration.machine_count(),
        &owned_program_load_requests,
        &program_update_script,
        cartridge_save_writeback_files,
        cartridge_save_writeback_script,
        joybus_bootstrap,
        joybus_mode_script,
        joybus_host_transfer_script,
        joybus_packet_script,
    )?;
    let has_input_or_joybus_scripts = input_script.has_pressed_keys_steps()
        || joybus_mode_script.has_joybus_mode_steps()
        || joybus_host_transfer_script.has_joybus_host_transfer_steps()
        || joybus_packet_script.has_joybus_packet_steps();
    let has_program_update_steps = program_update_script.has_program_update_steps();
    let has_step_writeback_steps = cartridge_save_writeback_script.has_writeback_steps();
    let run_outcome = if program_load_files.has_program_load_files() {
        if joybus_bootstrap.has_bootstrap_targets() || has_input_or_joybus_scripts || has_program_update_steps || has_step_writeback_steps {
            run_gba_linked_session_program_load_requests_on_emulation_thread_with_owner_configuration_and_program_updates(
                configuration,
                owned_program_load_requests.clone(),
                program_update_script.clone(),
                cartridge_save_writeback_script.clone(),
                input_script.clone(),
                joybus_bootstrap.clone(),
                joybus_mode_script.clone(),
                joybus_host_transfer_script.clone(),
                joybus_packet_script.clone(),
            )?
        } else {
            run_gba_linked_session_program_load_requests_on_emulation_thread(configuration, owned_program_load_requests.clone())?
        }
    } else if joybus_bootstrap.has_bootstrap_targets() {
        run_gba_linked_session_program_load_requests_on_emulation_thread_with_owner_configuration_and_program_updates(
            configuration,
            owned_program_load_requests,
            program_update_script.clone(),
            cartridge_save_writeback_script.clone(),
            input_script.clone(),
            joybus_bootstrap.clone(),
            joybus_mode_script.clone(),
            joybus_host_transfer_script.clone(),
            joybus_packet_script.clone(),
        )?
    } else if has_input_or_joybus_scripts || has_program_update_steps || has_step_writeback_steps {
        run_gba_linked_session_on_emulation_thread_with_owner_configuration_and_program_updates(
            configuration,
            program_update_script,
            cartridge_save_writeback_script.clone(),
            input_script.clone(),
            joybus_bootstrap.clone(),
            joybus_mode_script.clone(),
            joybus_host_transfer_script.clone(),
            joybus_packet_script.clone(),
        )?
    } else {
        run_gba_linked_session_on_emulation_thread(configuration)?
    };

    let mut writeback_reports = cartridge_save_writeback_script.write_reports_from_run_outcome(&run_outcome)?;
    writeback_reports.extend(cartridge_save_writeback_files.write_reports_from_run_outcome(&run_outcome)?);
    Ok(Some(append_writeback_reports_to_output(
        format_gba_linked_session_run_output(run_mode, output_detail, &run_outcome, &writeback_reports),
        &writeback_reports,
    )))
}

fn append_writeback_reports_to_output(
    mut formatted_output: String,
    writeback_reports: &[HeadlessGbaLinkedSessionCartridgeSaveWritebackReport],
) -> String {
    if writeback_reports.is_empty() {
        return formatted_output;
    }

    let summary_suffix = format!(" Cartridge save write-backs: {}.", writeback_reports.len());
    if let Some(first_detail_line_index) = formatted_output.find('\n') {
        formatted_output.insert_str(first_detail_line_index, &summary_suffix);
    } else {
        formatted_output.push_str(&summary_suffix);
    }

    formatted_output
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::run_headless_app_with_arguments;
    use crate::headless_gba_test_media::{
        build_boktai_test_cartridge_rom, build_branch_to_self_multiboot_payload, build_branch_to_self_test_bios, build_e_reader_test_cartridge_rom,
        build_gyro_test_cartridge_rom, build_pending_joybus_host_transfer_multiboot_payload, build_pending_joybus_host_transfer_sequence_multiboot_payload,
        build_test_cartridge_rom, build_tilt_test_cartridge_rom,
    };

    #[test]
    fn run_headless_app_with_arguments_loads_media_files_and_reports_boot_paths() {
        std::thread::Builder::new()
            .name("app-headless-main-load-media-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("load-media");
                let bios_file_path = temporary_directory.join("gba_bios.bin");
                let multiboot_ewram_file_path = temporary_directory.join("payload.mb");

                fs::write(&bios_file_path, build_branch_to_self_test_bios()).unwrap();
                fs::write(&multiboot_ewram_file_path, build_branch_to_self_multiboot_payload()).unwrap();

                let arguments = vec![
                    "gba-linked-run".to_owned(),
                    "--completed-frame-publications".to_owned(),
                    "0".to_owned(),
                    "--detailed-report".to_owned(),
                    "--bios-file".to_owned(),
                    format!("0={}", bios_file_path.display()),
                    "--multiboot-ewram-file".to_owned(),
                    format!("2={}", multiboot_ewram_file_path.display()),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();

                assert!(formatted_output.contains("GBA consoles: 3."));
                assert!(formatted_output.contains("Program load reports: 2."));
                assert!(formatted_output.contains("\nload-report session=0 console=0 kind=GameBoyAdvance boot=Bios firmware=Unknown("));
                assert!(formatted_output.contains("source=owner-provided"));
                assert!(formatted_output.contains("console=0 kind=GameBoyAdvance boot=Bios"));
                assert!(formatted_output.contains("cartridge=none"));
                assert!(!formatted_output.contains("\nload-report session=0 console=1 kind=GameBoyAdvance"));
                assert!(formatted_output.contains("\nload-report session=0 console=2 kind=GameBoyAdvance boot=Multiboot firmware=none cartridge=none"));
                assert!(formatted_output.contains("\nfinal-media session=0 console=0 kind=GameBoyAdvance boot=Bios firmware=Unknown("));
                assert!(formatted_output.contains(
                    "\nfinal-media session=0 console=1 kind=GameBoyAdvance boot=none firmware=none cartridge=none source=none cartridge-source-path=none"
                ));
                assert!(formatted_output.contains("\nfinal-media session=0 console=2 kind=GameBoyAdvance boot=Multiboot firmware=none cartridge=none"));

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_reports_frame_publication_batches_for_default_detailed_runs() {
        let formatted_output = run_headless_app_with_arguments(&["--detailed-report".to_owned()])
            .unwrap()
            .unwrap();

        assert!(formatted_output.contains("Published frames: 1."));
        assert!(formatted_output.contains("\nframe-publication-batch session=0 step=0 completed-frame-publications=1 consoles=1 digest=0x"));
        assert!(
            formatted_output
                .contains("\nframe-publication session=0 step=0 console=0 kind=GameBoyAdvance handoffs=1 frame=0 scanlines=160 digest=0x9D9C62FF4FAB0445")
        );
    }

    #[test]
    fn run_headless_app_with_arguments_reports_mixed_media_boot_precedence() {
        std::thread::Builder::new()
            .name("app-headless-main-mixed-media-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("mixed-media");
                let console_0_bios_file_path = temporary_directory.join("console-0-bios.bin");
                let console_0_cartridge_rom_file_path = temporary_directory.join("console-0.gba");
                let console_0_multiboot_file_path = temporary_directory.join("console-0.mb");
                let console_1_cartridge_rom_file_path = temporary_directory.join("console-1.gba");
                let console_1_multiboot_file_path = temporary_directory.join("console-1.mb");
                let console_2_multiboot_file_path = temporary_directory.join("console-2.mb");

                fs::write(&console_0_bios_file_path, build_branch_to_self_test_bios()).unwrap();
                fs::write(&console_0_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
                fs::write(&console_0_multiboot_file_path, build_branch_to_self_multiboot_payload()).unwrap();
                fs::write(&console_1_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
                fs::write(&console_1_multiboot_file_path, build_branch_to_self_multiboot_payload()).unwrap();
                fs::write(&console_2_multiboot_file_path, build_branch_to_self_multiboot_payload()).unwrap();

                let arguments = vec![
                    "gba-linked-run".to_owned(),
                    "--completed-frame-publications".to_owned(),
                    "0".to_owned(),
                    "--detailed-report".to_owned(),
                    "--bios-file".to_owned(),
                    format!("0={}", console_0_bios_file_path.display()),
                    "--cartridge-rom-file".to_owned(),
                    format!("0={}", console_0_cartridge_rom_file_path.display()),
                    "--multiboot-ewram-file".to_owned(),
                    format!("0={}", console_0_multiboot_file_path.display()),
                    "--cartridge-rom-file".to_owned(),
                    format!("1={}", console_1_cartridge_rom_file_path.display()),
                    "--multiboot-ewram-file".to_owned(),
                    format!("1={}", console_1_multiboot_file_path.display()),
                    "--multiboot-ewram-file".to_owned(),
                    format!("2={}", console_2_multiboot_file_path.display()),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();

                assert!(formatted_output.contains("GBA consoles: 3."));
                assert!(formatted_output.contains("Program load reports: 3."));
                assert!(formatted_output.contains(
                    "\nload-report session=0 console=0 kind=GameBoyAdvance boot=Bios firmware=Unknown("
                ));
                assert!(formatted_output.contains(
                    "\nload-report session=0 console=1 kind=GameBoyAdvance boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid)"
                ));
                assert!(formatted_output.contains(
                    "\nload-report session=0 console=2 kind=GameBoyAdvance boot=Multiboot firmware=none cartridge=none source=owner-provided cartridge-source-path=none"
                ));

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_loads_repeatable_e_reader_scan_card_files() {
        std::thread::Builder::new()
            .name("app-headless-main-e-reader-scan-card-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("e-reader-scan-cards");
                let cartridge_rom_file_path = temporary_directory.join("ereader.gba");
                let first_scan_card_file_path = temporary_directory.join("card-0.raw");
                let second_scan_card_file_path = temporary_directory.join("card-1.raw");

                fs::write(&cartridge_rom_file_path, build_e_reader_test_cartridge_rom(0x0002_0000)).unwrap();
                fs::write(&first_scan_card_file_path, [0x12, 0x34, 0x56]).unwrap();
                fs::write(&second_scan_card_file_path, [0x78, 0x9A]).unwrap();

                let arguments = vec![
                    "gba-linked-run".to_owned(),
                    "--completed-frame-publications".to_owned(),
                    "0".to_owned(),
                    "--detailed-report".to_owned(),
                    "--cartridge-rom-file".to_owned(),
                    format!("0={}", cartridge_rom_file_path.display()),
                    "--e-reader-scan-card-file".to_owned(),
                    format!("0={}", first_scan_card_file_path.display()),
                    "--e-reader-scan-card-file".to_owned(),
                    format!("0={}", second_scan_card_file_path.display()),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();

                assert!(formatted_output.contains("Program load reports: 1."));
                assert!(formatted_output.contains("\nload-report session=0 console=0 kind=GameBoyAdvance boot=SkipBios"));
                assert!(formatted_output.contains("cartridge="));
                assert!(formatted_output.contains("code=PSAE"));
                assert!(formatted_output.contains("\nfinal-media session=0 console=0 kind=GameBoyAdvance boot=SkipBios"));

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_applies_cartridge_sensor_steps() {
        std::thread::Builder::new()
            .name("app-headless-main-cartridge-sensor-steps-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("cartridge-sensor-steps");
                let boktai_rom_file_path = temporary_directory.join("boktai.gba");
                let gyro_rom_file_path = temporary_directory.join("gyro.gba");
                let tilt_rom_file_path = temporary_directory.join("tilt.gba");

                fs::write(&boktai_rom_file_path, build_boktai_test_cartridge_rom(0x0002_0000)).unwrap();
                fs::write(&gyro_rom_file_path, build_gyro_test_cartridge_rom(0x0002_0000)).unwrap();
                fs::write(&tilt_rom_file_path, build_tilt_test_cartridge_rom(0x0002_0000)).unwrap();

                let arguments = vec![
                    "gba-linked-step-batch".to_owned(),
                    "--cycles-per-step".to_owned(),
                    "0".to_owned(),
                    "--session-steps".to_owned(),
                    "1".to_owned(),
                    "--detailed-report".to_owned(),
                    "--cartridge-rom-file".to_owned(),
                    format!("0={}", boktai_rom_file_path.display()),
                    "--cartridge-rom-file".to_owned(),
                    format!("1={}", gyro_rom_file_path.display()),
                    "--cartridge-rom-file".to_owned(),
                    format!("2={}", tilt_rom_file_path.display()),
                    "--light-sensor-step".to_owned(),
                    "0=0=3".to_owned(),
                    "--gyro-sensor-step".to_owned(),
                    "1=0=0x0ABC".to_owned(),
                    "--tilt-sensor-step".to_owned(),
                    "2=0=0x0345=0x0678".to_owned(),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();

                assert!(formatted_output.contains("GBA consoles: 3."));
                assert!(formatted_output.contains("Program load reports: 3."));
                assert!(formatted_output.contains("Applied program updates: 3."));
                assert!(formatted_output.contains("\nprogram-update session=0 step=0 console=0 kind=GameBoyAdvance action=set-light-sensor-luminance"));
                assert!(formatted_output.contains("light-sensor-luminance=3"));
                assert!(formatted_output.contains("\nprogram-update session=0 step=0 console=1 kind=GameBoyAdvance action=set-gyro-sensor-sample"));
                assert!(formatted_output.contains("gyro-sensor-sample=0x0ABC"));
                assert!(formatted_output.contains("\nprogram-update session=0 step=0 console=2 kind=GameBoyAdvance action=set-tilt-sensor-samples"));
                assert!(formatted_output.contains("tilt-sensor-x-sample=0x0345 tilt-sensor-y-sample=0x0678"));

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_applies_e_reader_hardware_steps() {
        std::thread::Builder::new()
            .name("app-headless-main-e-reader-hardware-steps-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("e-reader-hardware-steps");
                let cartridge_rom_file_path = temporary_directory.join("ereader.gba");

                fs::write(&cartridge_rom_file_path, build_e_reader_test_cartridge_rom(0x0002_0000)).unwrap();

                let arguments = vec![
                    "gba-linked-step-batch".to_owned(),
                    "--cycles-per-step".to_owned(),
                    "0".to_owned(),
                    "--session-steps".to_owned(),
                    "4".to_owned(),
                    "--detailed-report".to_owned(),
                    "--cartridge-rom-file".to_owned(),
                    format!("0={}", cartridge_rom_file_path.display()),
                    "--e-reader-scan-enabled-step".to_owned(),
                    "0=0=1".to_owned(),
                    "--e-reader-scan-height-step".to_owned(),
                    "0=1=14".to_owned(),
                    "--e-reader-scan-advance-step".to_owned(),
                    "0=2".to_owned(),
                    "--e-reader-reset-step".to_owned(),
                    "0=3".to_owned(),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();

                assert!(formatted_output.contains("Program load reports: 1."));
                assert!(formatted_output.contains("Applied program updates: 4."));
                assert!(formatted_output.contains("\nload-report session=0 console=0 kind=GameBoyAdvance boot=SkipBios"));
                assert!(formatted_output.contains("code=PSAE"));
                assert!(formatted_output.contains("\nprogram-update session=0 step=0 console=0 kind=GameBoyAdvance action=set-e-reader-scan-enabled"));
                assert!(formatted_output.contains("e-reader-scan-enabled=true"));
                assert!(formatted_output.contains("\nprogram-update session=0 step=1 console=0 kind=GameBoyAdvance action=set-e-reader-scan-height"));
                assert!(formatted_output.contains("e-reader-scan-height=14"));
                assert!(formatted_output.contains("\nprogram-update session=0 step=2 console=0 kind=GameBoyAdvance action=advance-e-reader-scanline"));
                assert!(formatted_output.contains("e-reader-scanline-advanced=true"));
                assert!(formatted_output.contains("\nprogram-update session=0 step=3 console=0 kind=GameBoyAdvance action=reset-e-reader"));
                assert!(formatted_output.contains("e-reader-reset=true"));
                assert!(formatted_output.contains("\nfinal-media session=0 console=0 kind=GameBoyAdvance boot=SkipBios"));
                assert!(formatted_output.contains("provisioned_hardware=EReader"));

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_rejects_scan_cards_for_non_e_reader_cartridges_before_run() {
        std::thread::Builder::new()
            .name("app-headless-main-e-reader-preflight-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("e-reader-preflight");
                let cartridge_rom_file_path = temporary_directory.join("game.gba");
                let scan_card_file_path = temporary_directory.join("card.raw");

                fs::write(&cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
                fs::write(&scan_card_file_path, [0x12, 0x34]).unwrap();

                let arguments = vec![
                    "gba-linked-run".to_owned(),
                    "--cartridge-rom-file".to_owned(),
                    format!("0={}", cartridge_rom_file_path.display()),
                    "--e-reader-scan-card-file".to_owned(),
                    format!("0={}", scan_card_file_path.display()),
                ];

                let run_error = run_headless_app_with_arguments(&arguments).unwrap_err();

                assert_eq!(
                    run_error.message(),
                    "app-headless expected GBA console 0 to load a cartridge with provisioned e-reader hardware when --e-reader-scan-card-file was configured"
                );

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_writes_cartridge_save_output_files() {
        std::thread::Builder::new()
            .name("app-headless-main-cartridge-save-writeback-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("save-writeback");
                let cartridge_rom_file_path = temporary_directory.join("console-0.gba");
                let cartridge_save_file_path = temporary_directory.join("console-0.sav");
                let cartridge_save_output_file_path = temporary_directory.join("console-0-output.sav");

                let mut cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
                let mut cartridge_save_bytes = vec![0xFF; 0x0000_8000];
                cartridge_rom_bytes[0x0100..0x0106].copy_from_slice(b"SRAM_V");
                cartridge_save_bytes[0x1234] = 0x5A;
                cartridge_save_bytes[0x7FFF] = 0xC3;

                fs::write(&cartridge_rom_file_path, &cartridge_rom_bytes).unwrap();
                fs::write(&cartridge_save_file_path, &cartridge_save_bytes).unwrap();

                let arguments = vec![
                    "gba-linked-run".to_owned(),
                    "--completed-frame-publications".to_owned(),
                    "0".to_owned(),
                    "--cartridge-rom-file".to_owned(),
                    format!("0={}", cartridge_rom_file_path.display()),
                    "--cartridge-save-file".to_owned(),
                    format!("0={}", cartridge_save_file_path.display()),
                    "--cartridge-save-output-file".to_owned(),
                    format!("0={}", cartridge_save_output_file_path.display()),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();

                assert!(formatted_output.contains("Program load reports: 1."));
                assert!(formatted_output.contains("Cartridge save write-backs: 1."));
                assert_eq!(fs::read(&cartridge_save_output_file_path).unwrap(), cartridge_save_bytes);

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_reports_detailed_cartridge_save_writeback_lines() {
        std::thread::Builder::new()
            .name("app-headless-main-detailed-cartridge-save-writeback-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("detailed-save-writeback");
                let cartridge_rom_file_path = temporary_directory.join("console-0.gba");
                let cartridge_save_output_file_path = temporary_directory.join("console-0-output.sav");

                let mut cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
                cartridge_rom_bytes[0x0100..0x0106].copy_from_slice(b"SRAM_V");
                fs::write(&cartridge_rom_file_path, &cartridge_rom_bytes).unwrap();

                let arguments = vec![
                    "gba-linked-run".to_owned(),
                    "--completed-frame-publications".to_owned(),
                    "0".to_owned(),
                    "--detailed-report".to_owned(),
                    "--cartridge-rom-file".to_owned(),
                    format!("0={}", cartridge_rom_file_path.display()),
                    "--cartridge-save-output-file".to_owned(),
                    format!("0={}", cartridge_save_output_file_path.display()),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();
                let final_media_line_index = formatted_output
                    .find("\nfinal-media session=0 console=0 kind=GameBoyAdvance boot=SkipBios")
                    .unwrap();
                let writeback_line_index = formatted_output
                    .find(&format!(
                        "\ncartridge-save-writeback session=0 console=0 kind=GameBoyAdvance bytes=32768 path={:?} boot=SkipBios",
                        cartridge_save_output_file_path.display().to_string(),
                    ))
                    .unwrap();

                assert!(formatted_output.contains("Cartridge save write-backs: 1."));
                assert!(formatted_output.contains("\nfinal-media session=0 console=0 kind=GameBoyAdvance boot=SkipBios"));
                assert!(formatted_output.contains(&format!(
                    "\ncartridge-save-writeback session=0 console=0 kind=GameBoyAdvance bytes=32768 path={:?} boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,save=Sram,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid) source=owner-provided cartridge-source-path={:?}",
                    cartridge_save_output_file_path.display().to_string(),
                    cartridge_rom_file_path.display().to_string(),
                )));
                assert!(final_media_line_index < writeback_line_index);

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_writes_cartridge_save_output_files_for_step_loaded_cartridges() {
        std::thread::Builder::new()
            .name("app-headless-main-step-cartridge-save-writeback-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("step-save-writeback");
                let cartridge_rom_file_path = temporary_directory.join("console-0.gba");
                let cartridge_save_output_file_path = temporary_directory.join("console-0-output.sav");

                let mut cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
                cartridge_rom_bytes[0x0100..0x0106].copy_from_slice(b"SRAM_V");
                fs::write(&cartridge_rom_file_path, &cartridge_rom_bytes).unwrap();

                let arguments = vec![
                    "gba-linked-step-batch".to_owned(),
                    "--cycles-per-step".to_owned(),
                    "0".to_owned(),
                    "--session-steps".to_owned(),
                    "1".to_owned(),
                    "--detailed-report".to_owned(),
                    "--cartridge-rom-file-step".to_owned(),
                    format!("0=0={}", cartridge_rom_file_path.display()),
                    "--cartridge-save-output-file".to_owned(),
                    format!("0={}", cartridge_save_output_file_path.display()),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();
                let program_update_line_index = formatted_output
                    .find("\nprogram-update session=0 step=0 console=0 kind=GameBoyAdvance action=load")
                    .unwrap();
                let final_media_line_index = formatted_output
                    .find("\nfinal-media session=0 console=0 kind=GameBoyAdvance boot=SkipBios")
                    .unwrap();
                let writeback_line_index = formatted_output
                    .find(&format!(
                        "\ncartridge-save-writeback session=0 console=0 kind=GameBoyAdvance bytes=32768 path={:?} boot=SkipBios",
                        cartridge_save_output_file_path.display().to_string(),
                    ))
                    .unwrap();

                assert!(formatted_output.contains("Applied program updates: 1."));
                assert!(formatted_output.contains("Cartridge save write-backs: 1."));
                assert!(formatted_output.contains("\nfinal-media session=0 console=0 kind=GameBoyAdvance boot=SkipBios"));
                assert!(formatted_output.contains(&format!(
                    "source=owner-provided cartridge-source-path={:?}",
                    cartridge_rom_file_path.display().to_string(),
                )));
                assert!(formatted_output.contains(&format!(
                    "\ncartridge-save-writeback session=0 console=0 kind=GameBoyAdvance bytes=32768 path={:?} boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,save=Sram,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid) source=owner-provided cartridge-source-path={:?}",
                    cartridge_save_output_file_path.display().to_string(),
                    cartridge_rom_file_path.display().to_string(),
                )));
                assert!(program_update_line_index < final_media_line_index);
                assert!(final_media_line_index < writeback_line_index);
                assert_eq!(fs::read(&cartridge_save_output_file_path).unwrap(), vec![0xFF; 0x0000_8000]);

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_can_write_step_and_final_cartridge_save_outputs_across_same_step_replacement() {
        std::thread::Builder::new()
            .name("app-headless-main-step-and-final-cartridge-save-writeback-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("step-and-final-save-writeback");
                let initial_cartridge_rom_file_path = temporary_directory.join("initial.gba");
                let initial_cartridge_save_file_path = temporary_directory.join("initial.sav");
                let replacement_cartridge_rom_file_path = temporary_directory.join("replacement.gba");
                let pre_replace_cartridge_save_output_file_path = temporary_directory.join("before-replace.sav");
                let final_cartridge_save_output_file_path = temporary_directory.join("after-replace.sav");

                let mut initial_cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
                let mut initial_cartridge_save_bytes = vec![0xFF; 0x0000_8000];
                let mut replacement_cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
                initial_cartridge_rom_bytes[0x0100..0x0106].copy_from_slice(b"SRAM_V");
                replacement_cartridge_rom_bytes[0x0100..0x0106].copy_from_slice(b"SRAM_V");
                initial_cartridge_save_bytes[0x1234] = 0x5A;
                initial_cartridge_save_bytes[0x7FFF] = 0xC3;

                fs::write(&initial_cartridge_rom_file_path, &initial_cartridge_rom_bytes).unwrap();
                fs::write(&initial_cartridge_save_file_path, &initial_cartridge_save_bytes).unwrap();
                fs::write(&replacement_cartridge_rom_file_path, &replacement_cartridge_rom_bytes).unwrap();

                let arguments = vec![
                    "gba-linked-step-batch".to_owned(),
                    "--cycles-per-step".to_owned(),
                    "0".to_owned(),
                    "--session-steps".to_owned(),
                    "1".to_owned(),
                    "--detailed-report".to_owned(),
                    "--cartridge-rom-file".to_owned(),
                    format!("0={}", initial_cartridge_rom_file_path.display()),
                    "--cartridge-save-file".to_owned(),
                    format!("0={}", initial_cartridge_save_file_path.display()),
                    "--cartridge-save-output-file-step".to_owned(),
                    format!("0=0={}", pre_replace_cartridge_save_output_file_path.display()),
                    "--cartridge-rom-file-step".to_owned(),
                    format!("0=0={}", replacement_cartridge_rom_file_path.display()),
                    "--cartridge-save-output-file".to_owned(),
                    format!("0={}", final_cartridge_save_output_file_path.display()),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();
                let step_writeback_line_index = formatted_output
                    .find(&format!(
                        "\ncartridge-save-writeback session=0 step=0 console=0 kind=GameBoyAdvance bytes=32768 path={:?} boot=SkipBios",
                        pre_replace_cartridge_save_output_file_path.display().to_string(),
                    ))
                    .unwrap();
                let program_update_line_index = formatted_output
                    .find("\nprogram-update session=0 step=0 console=0 kind=GameBoyAdvance action=load")
                    .unwrap();
                let final_media_line_index = formatted_output
                    .find("\nfinal-media session=0 console=0 kind=GameBoyAdvance boot=SkipBios")
                    .unwrap();
                let final_writeback_line_index = formatted_output
                    .find(&format!(
                        "\ncartridge-save-writeback session=0 console=0 kind=GameBoyAdvance bytes=32768 path={:?} boot=SkipBios",
                        final_cartridge_save_output_file_path.display().to_string(),
                    ))
                    .unwrap();

                assert!(formatted_output.contains("Applied program updates: 1."));
                assert!(formatted_output.contains("Cartridge save write-backs: 2."));
                assert!(formatted_output.contains(&format!(
                    "\ncartridge-save-writeback session=0 step=0 console=0 kind=GameBoyAdvance bytes=32768 path={:?} boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,save=Sram,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid) source=owner-provided cartridge-source-path={:?}",
                    pre_replace_cartridge_save_output_file_path.display().to_string(),
                    initial_cartridge_rom_file_path.display().to_string(),
                )));
                assert!(formatted_output.contains(&format!(
                    "\ncartridge-save-writeback session=0 console=0 kind=GameBoyAdvance bytes=32768 path={:?} boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,save=Sram,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid) source=owner-provided cartridge-source-path={:?}",
                    final_cartridge_save_output_file_path.display().to_string(),
                    replacement_cartridge_rom_file_path.display().to_string(),
                )));
                assert!(step_writeback_line_index < program_update_line_index);
                assert!(program_update_line_index < final_media_line_index);
                assert!(final_media_line_index < final_writeback_line_index);
                assert_eq!(fs::read(&pre_replace_cartridge_save_output_file_path).unwrap(), initial_cartridge_save_bytes);
                assert_eq!(fs::read(&final_cartridge_save_output_file_path).unwrap(), vec![0xFF; 0x0000_8000]);

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_reports_provisioned_save_type_for_signatureless_seeded_carts() {
        std::thread::Builder::new()
            .name("app-headless-main-provisioned-save-type-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("provisioned-save-type");
                let cartridge_rom_file_path = temporary_directory.join("console-0.gba");
                let cartridge_save_file_path = temporary_directory.join("console-0.sav");

                fs::write(&cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
                fs::write(&cartridge_save_file_path, vec![0xFF; 0x0000_0200]).unwrap();

                let arguments = vec![
                    "gba-linked-run".to_owned(),
                    "--completed-frame-publications".to_owned(),
                    "0".to_owned(),
                    "--detailed-report".to_owned(),
                    "--cartridge-rom-file".to_owned(),
                    format!("0={}", cartridge_rom_file_path.display()),
                    "--cartridge-save-file".to_owned(),
                    format!("0={}", cartridge_save_file_path.display()),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();

                assert!(formatted_output.contains(
                    "\nload-report session=0 console=0 kind=GameBoyAdvance boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,save=Eeprom(detected=none),pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid)"
                ));

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_rejects_final_writebacks_for_cartridges_without_save_storage() {
        std::thread::Builder::new()
            .name("app-headless-main-no-save-writeback-rejection-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("no-save-writeback-rejection");
                let cartridge_rom_file_path = temporary_directory.join("console-0.gba");
                let cartridge_save_output_file_path = temporary_directory.join("console-0-output.sav");

                fs::write(&cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();

                let run_error = run_headless_app_with_arguments(&[
                    "gba-linked-run".to_owned(),
                    "--completed-frame-publications".to_owned(),
                    "0".to_owned(),
                    "--cartridge-rom-file".to_owned(),
                    format!("0={}", cartridge_rom_file_path.display()),
                    "--cartridge-save-output-file".to_owned(),
                    format!("0={}", cartridge_save_output_file_path.display()),
                ])
                .unwrap_err();

                assert_eq!(
                    run_error.message(),
                    "app-headless expected cartridge save bytes for GBA console 0 when --cartridge-save-output-file was configured"
                );
                assert!(!cartridge_save_output_file_path.exists());

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_allows_final_writebacks_after_step_save_updates_enable_signatureless_carts() {
        std::thread::Builder::new()
            .name("app-headless-main-signatureless-step-save-writeback-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("signatureless-step-save-writeback");
                let cartridge_rom_file_path = temporary_directory.join("console-0.gba");
                let cartridge_save_file_path = temporary_directory.join("console-0.sav");
                let cartridge_save_output_file_path = temporary_directory.join("console-0-output.sav");
                let seeded_cartridge_save_bytes = vec![0xFF; 0x0000_0200];

                fs::write(&cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
                fs::write(&cartridge_save_file_path, &seeded_cartridge_save_bytes).unwrap();

                let formatted_output = run_headless_app_with_arguments(&[
                    "gba-linked-step-batch".to_owned(),
                    "--cycles-per-step".to_owned(),
                    "0".to_owned(),
                    "--session-steps".to_owned(),
                    "1".to_owned(),
                    "--cartridge-rom-file".to_owned(),
                    format!("0={}", cartridge_rom_file_path.display()),
                    "--cartridge-save-file-step".to_owned(),
                    format!("0=0={}", cartridge_save_file_path.display()),
                    "--cartridge-save-output-file".to_owned(),
                    format!("0={}", cartridge_save_output_file_path.display()),
                ])
                .unwrap()
                .unwrap();

                assert!(formatted_output.contains("Cartridge save write-backs: 1."));
                assert_eq!(fs::read(&cartridge_save_output_file_path).unwrap(), seeded_cartridge_save_bytes);

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_applies_pressed_key_steps_and_reports_them() {
        let arguments = vec![
            "gba-linked-step-batch".to_owned(),
            "--cycles-per-step".to_owned(),
            "0".to_owned(),
            "--session-steps".to_owned(),
            "2".to_owned(),
            "--pressed-keys-step".to_owned(),
            "0=0=0x0001".to_owned(),
            "--pressed-keys-step".to_owned(),
            "0=1=0x0000".to_owned(),
            "--detailed-report".to_owned(),
        ];

        let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();

        assert!(formatted_output.contains("Applied input updates: 2."));
        assert!(formatted_output.contains("\ninput-update session=0 step=0 console=0 kind=GameBoyAdvance pressed-keys=0x0001 keypad-irq-requested=false"));
        assert!(formatted_output.contains("\ninput-update session=0 step=1 console=0 kind=GameBoyAdvance pressed-keys=0x0000 keypad-irq-requested=false"));
        assert!(formatted_output.contains("Published frames: 0."));
    }

    #[test]
    fn run_headless_app_with_arguments_applies_program_update_steps_and_reports_them() {
        std::thread::Builder::new()
            .name("app-headless-main-program-update-step-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("program-update-step");
                let cartridge_rom_file_path = temporary_directory.join("replacement.gba");

                fs::write(&cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();

                let arguments = vec![
                    "gba-linked-step-batch".to_owned(),
                    "--cycles-per-step".to_owned(),
                    "0".to_owned(),
                    "--session-steps".to_owned(),
                    "2".to_owned(),
                    "--detailed-report".to_owned(),
                    "--cartridge-rom-file-step".to_owned(),
                    format!("0=0={}", cartridge_rom_file_path.display()),
                    "--clear-program-step".to_owned(),
                    "0=1".to_owned(),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();

                assert!(formatted_output.contains("Program load reports: 0."));
                assert!(formatted_output.contains("Applied program updates: 2."));
                assert!(
                    formatted_output.contains(&format!(
                        "\nprogram-update session=0 step=0 console=0 kind=GameBoyAdvance action=load replaced-boot=none replaced-firmware=none replaced-cartridge=none replaced-source=none replaced-cartridge-source-path=none boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid) source=owner-provided cartridge-source-path={:?}",
                        cartridge_rom_file_path.display().to_string(),
                    ))
                );
                assert!(formatted_output.contains("\nprogram-update session=0 step=1 console=0 kind=GameBoyAdvance action=clear"));
                assert!(
                    formatted_output.contains(
                        "\nfinal-media session=0 console=0 kind=GameBoyAdvance boot=none firmware=none cartridge=none source=none cartridge-source-path=none"
                    )
                );

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_keeps_initial_load_reports_distinct_from_final_media_after_program_replacement() {
        std::thread::Builder::new()
            .name("app-headless-main-program-update-initial-load-report-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("program-update-initial-load-report");
                let initial_cartridge_rom_file_path = temporary_directory.join("initial.gba");
                let replacement_cartridge_rom_file_path = temporary_directory.join("replacement.gba");

                fs::write(&initial_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
                fs::write(&replacement_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();

                let arguments = vec![
                    "gba-linked-step-batch".to_owned(),
                    "--cycles-per-step".to_owned(),
                    "0".to_owned(),
                    "--session-steps".to_owned(),
                    "1".to_owned(),
                    "--detailed-report".to_owned(),
                    "--cartridge-rom-file".to_owned(),
                    format!("0={}", initial_cartridge_rom_file_path.display()),
                    "--cartridge-rom-file-step".to_owned(),
                    format!("0=0={}", replacement_cartridge_rom_file_path.display()),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();

                assert!(formatted_output.contains("Program load reports: 1."));
                assert!(formatted_output.contains("Applied program updates: 1."));
                assert!(
                    formatted_output.contains(&format!(
                        "\nload-report session=0 console=0 kind=GameBoyAdvance boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid) source=owner-provided cartridge-source-path={:?}",
                        initial_cartridge_rom_file_path.display().to_string(),
                    ))
                );
                assert!(
                    formatted_output.contains(&format!(
                        "\nprogram-update session=0 step=0 console=0 kind=GameBoyAdvance action=load replaced-boot=SkipBios replaced-firmware=none replaced-cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid) replaced-source=owner-provided replaced-cartridge-source-path={:?} boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid) source=owner-provided cartridge-source-path={:?}",
                        initial_cartridge_rom_file_path.display().to_string(),
                        replacement_cartridge_rom_file_path.display().to_string(),
                    ))
                );
                assert!(
                    formatted_output.contains(&format!(
                        "\nfinal-media session=0 console=0 kind=GameBoyAdvance boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid) source=owner-provided cartridge-source-path={:?}",
                        replacement_cartridge_rom_file_path.display().to_string(),
                    ))
                );

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_reports_a_joybus_mode_error_for_blank_packet_scripts() {
        let arguments = vec![
            "gba-linked-step-batch".to_owned(),
            "--cycles-per-step".to_owned(),
            "0".to_owned(),
            "--session-steps".to_owned(),
            "1".to_owned(),
            "--joybus-packet-step".to_owned(),
            "0=0=0x00".to_owned(),
        ];

        let run_error = run_headless_app_with_arguments(&arguments).unwrap_err();

        assert_eq!(
            run_error.message(),
            "app-headless expected GBA console 0 to already be in JoyBus mode before session step 0 when --joybus-packet-step was configured"
        );
    }

    #[test]
    fn run_headless_app_with_arguments_bootstraps_joybus_mode_for_blank_packet_scripts() {
        std::thread::Builder::new()
            .name("app-headless-main-joybus-bootstrap-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let arguments = vec![
                    "gba-linked-step-batch".to_owned(),
                    "--cycles-per-step".to_owned(),
                    "0".to_owned(),
                    "--session-steps".to_owned(),
                    "1".to_owned(),
                    "--game-boy-player-joybus-bootstrap-console".to_owned(),
                    "0".to_owned(),
                    "--joybus-packet-step".to_owned(),
                    "0=0=0x00".to_owned(),
                    "--detailed-report".to_owned(),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();

                assert!(formatted_output.contains("Program load reports: 1."));
                assert!(formatted_output.contains("Applied JoyBus mode updates: 0."));
                assert!(formatted_output.contains("Applied JoyBus host transfer updates: 0."));
                assert!(formatted_output.contains("Applied JoyBus packet updates: 1."));
                assert!(formatted_output.contains(
                    "\nload-report session=0 console=0 kind=GameBoyAdvance boot=Multiboot firmware=none cartridge=none source=synthesized-game-boy-player-joybus-bootstrap"
                ));
                assert!(formatted_output.contains(
                    "\njoybus-packet-batch session=0 step=0 packet-updates=1 consoles=1 digest=0x"
                ));
                assert!(formatted_output.contains("\njoybus-packet-update session=0 step=0 console=0 kind=GameBoyAdvance command=Poll command-packet=0x00"));
                assert!(formatted_output.contains("response=Status("));
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_applies_joybus_mode_steps_for_media_backed_packet_scripts() {
        std::thread::Builder::new()
            .name("app-headless-main-joybus-mode-step-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("joybus-mode-step");
                let cartridge_rom_file_path = temporary_directory.join("console-0.gba");

                fs::write(&cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();

                let arguments = vec![
                    "gba-linked-step-batch".to_owned(),
                    "--cycles-per-step".to_owned(),
                    "0".to_owned(),
                    "--session-steps".to_owned(),
                    "1".to_owned(),
                    "--detailed-report".to_owned(),
                    "--cartridge-rom-file".to_owned(),
                    format!("0={}", cartridge_rom_file_path.display()),
                    "--joybus-mode-step".to_owned(),
                    "0=0=0x0040=0x0030".to_owned(),
                    "--joybus-packet-step".to_owned(),
                    "0=0=0x00".to_owned(),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();

                assert!(formatted_output.contains("Program load reports: 1."));
                assert!(formatted_output.contains("Applied JoyBus mode updates: 1."));
                assert!(formatted_output.contains("Applied JoyBus host transfer updates: 0."));
                assert!(formatted_output.contains("Applied JoyBus packet updates: 1."));
                assert!(formatted_output.contains("\nload-report session=0 console=0 kind=GameBoyAdvance boot=SkipBios"));
                assert!(formatted_output.contains("\njoybus-mode-batch session=0 step=0 mode-updates=1 consoles=1 digest=0x"));
                assert!(formatted_output.contains("\njoybus-packet-batch session=0 step=0 packet-updates=1 consoles=1 digest=0x"));
                assert!(formatted_output.contains("\njoybus-mode-update session=0 step=0 console=0 kind=GameBoyAdvance control=0x0040 status=0x0030"));
                assert!(
                    formatted_output.contains(
                        "\njoybus-packet-update session=0 step=0 console=0 kind=GameBoyAdvance command=Poll command-packet=0x00 response=Status(0x30)"
                    )
                );

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_applies_joybus_host_transfer_steps_for_media_backed_packet_scripts() {
        std::thread::Builder::new()
            .name("app-headless-main-joybus-host-transfer-step-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("joybus-host-transfer-step");
                let cartridge_rom_file_path = temporary_directory.join("console-0.gba");

                fs::write(&cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();

                let arguments = vec![
                    "gba-linked-step-batch".to_owned(),
                    "--cycles-per-step".to_owned(),
                    "0".to_owned(),
                    "--session-steps".to_owned(),
                    "1".to_owned(),
                    "--detailed-report".to_owned(),
                    "--cartridge-rom-file".to_owned(),
                    format!("0={}", cartridge_rom_file_path.display()),
                    "--joybus-host-transfer-step".to_owned(),
                    "0=0=0x0040=0x0030=0x11223344".to_owned(),
                    "--joybus-packet-step".to_owned(),
                    "0=0=0x00".to_owned(),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();

                assert!(formatted_output.contains("Program load reports: 1."));
                assert!(formatted_output.contains("Applied JoyBus mode updates: 0."));
                assert!(formatted_output.contains("Applied JoyBus host transfer updates: 1."));
                assert!(formatted_output.contains("Applied JoyBus packet updates: 1."));
                assert!(formatted_output.contains("\nload-report session=0 console=0 kind=GameBoyAdvance boot=SkipBios"));
                assert!(formatted_output.contains("\njoybus-host-transfer-batch session=0 step=0 host-transfer-updates=1 consoles=1 digest=0x"));
                assert!(formatted_output.contains("\njoybus-packet-batch session=0 step=0 packet-updates=1 consoles=1 digest=0x"));
                assert!(
                    formatted_output.contains(
                        "\njoybus-host-transfer-update session=0 step=0 console=0 kind=GameBoyAdvance control=0x0040 status=0x0030 transmit=0x11223344"
                    )
                );
                assert!(
                    formatted_output.contains(
                        "\njoybus-packet-update session=0 step=0 console=0 kind=GameBoyAdvance command=Poll command-packet=0x00 response=Status(0x38)"
                    )
                );

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_waits_for_media_driven_joybus_host_work_without_a_step_target() {
        std::thread::Builder::new()
            .name("app-headless-main-wait-joybus-host-work-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("wait-joybus-host-work");
                let multiboot_ewram_file_path = temporary_directory.join("pending-host-work.mb");

                fs::write(
                    &multiboot_ewram_file_path,
                    build_pending_joybus_host_transfer_multiboot_payload(0x1122_3344),
                )
                .unwrap();

                let arguments = vec![
                    "gba-linked-wait-joybus-host-work".to_owned(),
                    "--detailed-report".to_owned(),
                    "--multiboot-ewram-file".to_owned(),
                    format!("0={}", multiboot_ewram_file_path.display()),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();

                assert!(formatted_output.contains("Dolrus headless linked-session JoyBus host-work wait completed."));
                assert!(formatted_output.contains("Program load reports: 1."));
                assert!(formatted_output.contains("Serviced JoyBus commands: 1."));
                assert!(formatted_output.contains("Blocked JoyBus waits: 1."));
                assert!(formatted_output.contains("Session steps: 1."));
                assert!(formatted_output.contains(
                    "\nload-report session=0 console=0 kind=GameBoyAdvance boot=Multiboot firmware=none cartridge=none source=owner-provided cartridge-source-path=none"
                ));
                assert!(
                    formatted_output.contains(
                        "\njoybus-wait session=0 step=0 pending-commands=1 serviced-commands=1 completed-frame-publications="
                    )
                );
                assert!(formatted_output.contains("\njoybus-blocked-batch session=0 step=0 blocked-commands=1 consoles=1 digest=0x"));
                assert!(formatted_output.contains(
                    "\njoybus-blocked session=0 step=0 console=0 kind=GameBoyAdvance command=Transfer control=0x0040 status=0x0038 transmit=0x11223344"
                ));
                assert!(formatted_output.contains("\njoybus-command-batch session=0 step=0 serviced-commands=1 consoles=1 digest=0x"));
                assert!(formatted_output.contains(
                    "\njoybus-command session=0 step=0 console=0 kind=GameBoyAdvance command=Transfer response=TransferData(0x11223344,0x38)"
                ));

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_can_wait_for_multiple_media_driven_joybus_host_work_batches() {
        std::thread::Builder::new()
            .name("app-headless-main-wait-multi-joybus-host-work-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("wait-multi-joybus-host-work");
                let multiboot_ewram_file_path = temporary_directory.join("pending-host-work-sequence.mb");

                fs::write(
                    &multiboot_ewram_file_path,
                    build_pending_joybus_host_transfer_sequence_multiboot_payload(&[0x1122_3344, 0x5566_7788]),
                )
                .unwrap();

                let arguments = vec![
                    "gba-linked-wait-joybus-host-work".to_owned(),
                    "--joybus-host-work-batches".to_owned(),
                    "2".to_owned(),
                    "--detailed-report".to_owned(),
                    "--multiboot-ewram-file".to_owned(),
                    format!("0={}", multiboot_ewram_file_path.display()),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();

                assert!(formatted_output.contains("Dolrus headless linked-session JoyBus host-work wait completed."));
                assert!(formatted_output.contains("Program load reports: 1."));
                assert!(formatted_output.contains("Serviced JoyBus commands: 2."));
                assert!(formatted_output.contains("Blocked JoyBus waits: 2."));
                assert!(formatted_output.contains("Session steps: 2."));
                assert!(formatted_output.contains("\njoybus-wait session=0 step=0 pending-commands=1 serviced-commands=1 completed-frame-publications="));
                assert!(formatted_output.contains("\njoybus-wait session=0 step=1 pending-commands=1 serviced-commands=1 completed-frame-publications="));
                assert!(formatted_output.contains("\njoybus-blocked-batch session=0 step=0 blocked-commands=1 consoles=1 digest=0x"));
                assert!(formatted_output.contains("\njoybus-command-batch session=0 step=0 serviced-commands=1 consoles=1 digest=0x"));
                assert!(formatted_output.contains(
                    "\njoybus-blocked session=0 step=0 console=0 kind=GameBoyAdvance command=Transfer control=0x0040 status=0x0038 transmit=0x11223344"
                ));
                assert!(
                    formatted_output
                        .contains("\njoybus-command session=0 step=0 console=0 kind=GameBoyAdvance command=Transfer response=TransferData(0x11223344,0x38)")
                );
                assert!(formatted_output.contains("\njoybus-blocked session=0 step=1 console=0 kind=GameBoyAdvance command=Transfer"));
                assert!(formatted_output.contains("transmit=0x55667788"));
                assert!(formatted_output.contains("\njoybus-blocked-batch session=0 step=1 blocked-commands=1 consoles=1 digest=0x"));
                assert!(formatted_output.contains("\njoybus-command-batch session=0 step=1 serviced-commands=1 consoles=1 digest=0x"));
                assert!(
                    formatted_output
                        .contains("\njoybus-command session=0 step=1 console=0 kind=GameBoyAdvance command=Transfer response=TransferData(0x55667788,0x38)")
                );

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_keeps_waited_joybus_batch_lines_distinct_across_cli_workflows() {
        std::thread::Builder::new()
            .name("app-headless-main-joybus-workflow-drift-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("joybus-workflow-drift");
                let console_0_payload_file_path = temporary_directory.join("console-0-pending-host-work.mb");
                let console_1_payload_file_path = temporary_directory.join("console-1-pending-host-work.mb");

                fs::write(&console_0_payload_file_path, build_pending_joybus_host_transfer_multiboot_payload(0x1122_3344)).unwrap();
                fs::write(&console_1_payload_file_path, build_pending_joybus_host_transfer_multiboot_payload(0x5566_7788)).unwrap();

                let baseline_output = run_headless_app_with_arguments(&[
                    "gba-linked-wait-joybus-host-work".to_owned(),
                    "--detailed-report".to_owned(),
                    "--multiboot-ewram-file".to_owned(),
                    format!("0={}", console_0_payload_file_path.display()),
                    "--multiboot-ewram-file".to_owned(),
                    format!("1={}", console_1_payload_file_path.display()),
                ])
                .unwrap()
                .unwrap();
                let count_drift_output = run_headless_app_with_arguments(&[
                    "gba-linked-wait-joybus-host-work".to_owned(),
                    "--detailed-report".to_owned(),
                    "--multiboot-ewram-file".to_owned(),
                    format!("0={}", console_0_payload_file_path.display()),
                ])
                .unwrap()
                .unwrap();
                let assignment_drift_output = run_headless_app_with_arguments(&[
                    "gba-linked-wait-joybus-host-work".to_owned(),
                    "--detailed-report".to_owned(),
                    "--multiboot-ewram-file".to_owned(),
                    format!("0={}", console_1_payload_file_path.display()),
                    "--multiboot-ewram-file".to_owned(),
                    format!("1={}", console_0_payload_file_path.display()),
                ])
                .unwrap()
                .unwrap();

                let baseline_blocked_batch_line = extract_report_line(&baseline_output, "joybus-blocked-batch ");
                let count_drift_blocked_batch_line = extract_report_line(&count_drift_output, "joybus-blocked-batch ");
                let assignment_drift_blocked_batch_line = extract_report_line(&assignment_drift_output, "joybus-blocked-batch ");
                let baseline_command_batch_line = extract_report_line(&baseline_output, "joybus-command-batch ");
                let count_drift_command_batch_line = extract_report_line(&count_drift_output, "joybus-command-batch ");
                let assignment_drift_command_batch_line = extract_report_line(&assignment_drift_output, "joybus-command-batch ");

                assert_ne!(baseline_blocked_batch_line, count_drift_blocked_batch_line);
                assert_ne!(baseline_blocked_batch_line, assignment_drift_blocked_batch_line);
                assert_ne!(count_drift_blocked_batch_line, assignment_drift_blocked_batch_line);
                assert_ne!(baseline_command_batch_line, count_drift_command_batch_line);
                assert_ne!(baseline_command_batch_line, assignment_drift_command_batch_line);
                assert_ne!(count_drift_command_batch_line, assignment_drift_command_batch_line);
                assert!(baseline_blocked_batch_line.starts_with("joybus-blocked-batch session=0 step=0 blocked-commands=2 consoles=2 digest=0x"));
                assert!(count_drift_blocked_batch_line.starts_with("joybus-blocked-batch session=0 step=0 blocked-commands=1 consoles=1 digest=0x"));
                assert!(assignment_drift_blocked_batch_line.starts_with("joybus-blocked-batch session=0 step=0 blocked-commands=2 consoles=2 digest=0x"));
                assert!(baseline_command_batch_line.starts_with("joybus-command-batch session=0 step=0 serviced-commands=2 consoles=2 digest=0x"));
                assert!(count_drift_command_batch_line.starts_with("joybus-command-batch session=0 step=0 serviced-commands=1 consoles=1 digest=0x"));
                assert!(assignment_drift_command_batch_line.starts_with("joybus-command-batch session=0 step=0 serviced-commands=2 consoles=2 digest=0x"));
                assert_eq!(
                    extract_report_lines(&baseline_output, "joybus-blocked "),
                    vec![
                        "joybus-blocked session=0 step=0 console=0 kind=GameBoyAdvance command=Transfer control=0x0040 status=0x0038 transmit=0x11223344",
                        "joybus-blocked session=0 step=0 console=1 kind=GameBoyAdvance command=Transfer control=0x0040 status=0x0038 transmit=0x55667788",
                    ]
                );
                assert_eq!(
                    extract_report_lines(&assignment_drift_output, "joybus-blocked "),
                    vec![
                        "joybus-blocked session=0 step=0 console=0 kind=GameBoyAdvance command=Transfer control=0x0040 status=0x0038 transmit=0x55667788",
                        "joybus-blocked session=0 step=0 console=1 kind=GameBoyAdvance command=Transfer control=0x0040 status=0x0038 transmit=0x11223344",
                    ]
                );
                assert_eq!(
                    extract_report_lines(&baseline_output, "joybus-command "),
                    vec![
                        "joybus-command session=0 step=0 console=0 kind=GameBoyAdvance command=Transfer response=TransferData(0x11223344,0x38)",
                        "joybus-command session=0 step=0 console=1 kind=GameBoyAdvance command=Transfer response=TransferData(0x55667788,0x38)",
                    ]
                );
                assert_eq!(
                    extract_report_lines(&assignment_drift_output, "joybus-command "),
                    vec![
                        "joybus-command session=0 step=0 console=0 kind=GameBoyAdvance command=Transfer response=TransferData(0x55667788,0x38)",
                        "joybus-command session=0 step=0 console=1 kind=GameBoyAdvance command=Transfer response=TransferData(0x11223344,0x38)",
                    ]
                );

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    fn create_temporary_media_directory(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_directory = std::env::temp_dir().join(format!("dolrus-app-headless-{test_name}-{}-{unique_suffix}", std::process::id()));

        if temporary_directory.exists() {
            fs::remove_dir_all(&temporary_directory).unwrap();
        }
        fs::create_dir_all(&temporary_directory).unwrap();

        temporary_directory
    }

    fn extract_report_line(
        formatted_output: &str,
        prefix: &str,
    ) -> String {
        formatted_output
            .lines()
            .find(|report_line| report_line.starts_with(prefix))
            .unwrap()
            .to_owned()
    }

    fn extract_report_lines(
        formatted_output: &str,
        prefix: &str,
    ) -> Vec<String> {
        formatted_output
            .lines()
            .filter(|report_line| report_line.starts_with(prefix))
            .map(str::to_owned)
            .collect()
    }
}
