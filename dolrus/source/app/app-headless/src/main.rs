mod headless_app_command;
mod headless_gba_cartridge_inspection;
mod headless_gba_keypad_text;
mod headless_gba_linked_session_applied_input_update;
mod headless_gba_linked_session_applied_joybus_host_transfer_update;
mod headless_gba_linked_session_applied_joybus_mode_update;
mod headless_gba_linked_session_applied_joybus_packet_update;
mod headless_gba_linked_session_applied_program_update;
mod headless_gba_linked_session_bitmap_capture;
mod headless_gba_linked_session_cartridge_save_writeback_capture;
mod headless_gba_linked_session_cartridge_save_writeback_files;
mod headless_gba_linked_session_cartridge_save_writeback_script;
mod headless_gba_linked_session_command_execution;
mod headless_gba_linked_session_completed_frame_counts;
mod headless_gba_linked_session_driver;
mod headless_gba_linked_session_driver_reporting;
mod headless_gba_linked_session_frame_grid;
mod headless_gba_linked_session_frame_output_formatter;
mod headless_gba_linked_session_html_viewer;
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
mod headless_gc_wii_disc_boot_state;
mod headless_gc_wii_disc_diagnostics;
mod headless_gc_wii_disc_inspection;
mod headless_gc_wii_disc_main_dol_step;
mod headless_gc_wii_json_artifact_writer;

use common_errors::DolrusError;
use common_logging::initialize_logging;
use platform_browser_launch::open_html_viewer_file_path_in_default_browser;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::headless_app_command::HeadlessAppCommand;
use crate::headless_gba_cartridge_inspection::inspect_gba_cartridge_and_format_output;
use crate::headless_gba_linked_session_command_execution::run_gba_linked_session_command;
use crate::headless_gc_wii_disc_boot_state::boot_gc_wii_disc_to_launch_state_and_format_output;
use crate::headless_gc_wii_disc_diagnostics::run_gc_wii_disc_diagnostics_and_format_output;
use crate::headless_gc_wii_disc_inspection::inspect_gc_wii_disc_and_format_output;
use crate::headless_gc_wii_disc_main_dol_step::step_gc_wii_disc_main_dol_and_format_output;

fn main() {
    let _logging_was_initialized = initialize_logging();

    match run_headless_app() {
        Ok(Some(summary_line)) => {
            if let Err(error) = write_stdout_text(&format!("{summary_line}\n")) {
                let _stderr_write_result = write_stderr_text(&format!("Dolrus headless run failed: {error}\n"));
                std::process::exit(1);
            }
        }
        Ok(None) => {}
        Err(error) => {
            let _stderr_write_result = write_stderr_text(&format!("Dolrus headless run failed: {error}\n"));
            std::process::exit(1);
        }
    }
}

fn run_headless_app() -> Result<Option<String>, DolrusError> {
    run_headless_app_with_arguments(&std::env::args().skip(1).collect::<Vec<_>>())
}

fn run_headless_app_with_arguments(arguments: &[String]) -> Result<Option<String>, DolrusError> {
    let working_directory =
        std::env::current_dir().map_err(|error| DolrusError::new(format!("app-headless could not determine the current working directory: {error}")))?;

    run_headless_app_with_arguments_and_working_directory(arguments, &working_directory)
}

fn run_headless_app_with_arguments_and_working_directory(
    arguments: &[String],
    working_directory: &std::path::Path,
) -> Result<Option<String>, DolrusError> {
    run_headless_app_with_arguments_and_working_directory_and_html_viewer_opener(arguments, working_directory, open_html_viewer_file_path_in_default_browser)
}

fn run_headless_app_with_arguments_and_working_directory_and_html_viewer_opener<HtmlViewerOpener>(
    arguments: &[String],
    working_directory: &Path,
    html_viewer_opener: HtmlViewerOpener,
) -> Result<Option<String>, DolrusError>
where
    HtmlViewerOpener: Fn(&Path, &Path) -> Result<PathBuf, DolrusError> + Copy,
{
    match HeadlessAppCommand::parse_with_working_directory(arguments, working_directory)? {
        HeadlessAppCommand::HelpRequested => {
            let _stdout_was_written = write_stdout_text(&format!("{}\n", HeadlessAppCommand::help_text()))?;
            Ok(None)
        }
        HeadlessAppCommand::BootGcWiiDiscState { boot_state_request } => Ok(Some(boot_gc_wii_disc_to_launch_state_and_format_output(&boot_state_request)?)),
        HeadlessAppCommand::RunGcWiiDiscDiagnostics { diagnostics_request } => Ok(Some(run_gc_wii_disc_diagnostics_and_format_output(&diagnostics_request)?)),
        HeadlessAppCommand::StepGcWiiDiscMainDol { step_request } => Ok(Some(step_gc_wii_disc_main_dol_and_format_output(&step_request)?)),
        HeadlessAppCommand::InspectGcWiiDisc { inspection_request } => Ok(Some(inspect_gc_wii_disc_and_format_output(&inspection_request)?)),
        HeadlessAppCommand::InspectGbaCartridge { inspection_request } => Ok(Some(inspect_gba_cartridge_and_format_output(&inspection_request)?)),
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
            working_directory,
            html_viewer_opener,
            None,
            false,
            None,
        ),
        HeadlessAppCommand::RenderGbaLinkedSessionHtml {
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
            html_viewer_output_file_path,
            open_html_viewer_after_render,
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
            working_directory,
            html_viewer_opener,
            Some(html_viewer_output_file_path.as_str()),
            open_html_viewer_after_render,
            None,
        ),
        HeadlessAppCommand::RenderGbaLinkedSessionBitmap {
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
            bitmap_output_file_path,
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
            working_directory,
            html_viewer_opener,
            None,
            false,
            Some(bitmap_output_file_path.as_str()),
        ),
        HeadlessAppCommand::RenderGbaLinkedSessionArtifacts {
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
            html_viewer_output_file_path,
            open_html_viewer_after_render,
            bitmap_output_file_path,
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
            working_directory,
            html_viewer_opener,
            Some(html_viewer_output_file_path.as_str()),
            open_html_viewer_after_render,
            Some(bitmap_output_file_path.as_str()),
        ),
    }
}

fn write_stdout_text(output_text: &str) -> Result<bool, DolrusError> {
    write_text_to_output(std::io::stdout().lock(), output_text, "stdout")
}

fn write_stderr_text(output_text: &str) -> Result<bool, DolrusError> {
    write_text_to_output(std::io::stderr().lock(), output_text, "stderr")
}

fn write_text_to_output(
    mut output_writer: impl Write,
    output_text: &str,
    output_name: &str,
) -> Result<bool, DolrusError> {
    match output_writer
        .write_all(output_text.as_bytes())
        .and_then(|()| output_writer.flush())
    {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => Ok(false),
        Err(error) => Err(DolrusError::new(format!("app-headless failed writing {output_name}: {error}"))),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::{self, Write};
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};
    use std::time::{SystemTime, UNIX_EPOCH};

    use emulation_gba_link::GbaGameBoyPlayerJoybusCommand;

    use super::{
        run_headless_app_with_arguments, run_headless_app_with_arguments_and_working_directory,
        run_headless_app_with_arguments_and_working_directory_and_html_viewer_opener, write_text_to_output,
    };
    use crate::headless_gba_linked_session_bitmap_capture::{GBA_BITMAP_CAPTURE_BANNER_HEIGHT, GBA_BITMAP_CAPTURE_CONSOLE_TILE_HEIGHT};
    use crate::headless_gba_test_media::{
        build_boktai_test_cartridge_rom, build_branch_to_self_multiboot_payload, build_branch_to_self_test_bios, build_e_reader_test_cartridge_rom,
        build_gyro_test_cartridge_rom, build_pending_joybus_host_transfer_multiboot_payload, build_pending_joybus_host_transfer_sequence_multiboot_payload,
        build_test_cartridge_rom, build_tilt_test_cartridge_rom,
    };

    struct BrokenPipeWriter;

    impl Write for BrokenPipeWriter {
        fn write(
            &mut self,
            _buffer: &[u8],
        ) -> io::Result<usize> {
            Err(io::Error::new(io::ErrorKind::BrokenPipe, "stdout consumer closed"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    struct FailingWriter;

    impl Write for FailingWriter {
        fn write(
            &mut self,
            _buffer: &[u8],
        ) -> io::Result<usize> {
            Err(io::Error::new(io::ErrorKind::Other, "disk full"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn write_text_to_output_writes_output_text_to_writers() {
        let mut written_bytes = Vec::new();

        let output_was_written = write_text_to_output(&mut written_bytes, "summary line\n", "stdout").unwrap();

        assert!(output_was_written);
        assert_eq!(String::from_utf8(written_bytes).unwrap(), "summary line\n");
    }

    #[test]
    fn write_text_to_output_treats_broken_pipe_as_a_non_fatal_output_close() {
        let output_was_written = write_text_to_output(BrokenPipeWriter, "summary line\n", "stdout").unwrap();

        assert!(!output_was_written);
    }

    #[test]
    fn write_text_to_output_reports_non_broken_pipe_failures() {
        let write_error = write_text_to_output(FailingWriter, "summary line\n", "stdout").unwrap_err();

        assert_eq!(format!("{write_error}"), "app-headless failed writing stdout: disk full");
    }

    #[test]
    fn run_headless_app_with_arguments_can_inspect_gba_cartridge_media_without_booting_a_machine() {
        std::thread::Builder::new()
            .name("app-headless-main-gba-cartridge-inspection-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("gba-cartridge-inspection");
                let cartridge_rom_file_path = temporary_directory.join("ereader.gba");
                let cartridge_save_file_path = temporary_directory.join("ereader.sav");
                let first_scan_card_file_path = temporary_directory.join("card-0.raw");
                let second_scan_card_file_path = temporary_directory.join("card-1.raw");

                fs::write(&cartridge_rom_file_path, build_e_reader_test_cartridge_rom(0x0008_0000)).unwrap();
                fs::write(&cartridge_save_file_path, vec![0xA5; 0x0002_0000]).unwrap();
                fs::write(&first_scan_card_file_path, [0x11, 0x22, 0x33, 0x44]).unwrap();
                fs::write(&second_scan_card_file_path, [0x55, 0x66, 0x77, 0x88]).unwrap();

                let formatted_output = run_headless_app_with_arguments(&[
                    "gba-cartridge-inspect".to_owned(),
                    "--cartridge-rom-file".to_owned(),
                    cartridge_rom_file_path.display().to_string(),
                    "--cartridge-save-file".to_owned(),
                    cartridge_save_file_path.display().to_string(),
                    "--e-reader-scan-card-file".to_owned(),
                    first_scan_card_file_path.display().to_string(),
                    "--e-reader-scan-card-file".to_owned(),
                    second_scan_card_file_path.display().to_string(),
                ])
                .unwrap()
                .unwrap();

                assert!(formatted_output.contains("Dolrus headless GBA cartridge inspection completed."));
                assert!(formatted_output.contains(&format!("cartridge-rom path={}", cartridge_rom_file_path.display())));
                assert!(formatted_output.contains(&format!("cartridge-save path={} loaded-bytes=131072", cartridge_save_file_path.display())));
                assert!(formatted_output.contains("e-reader-scan-cards queued=2"));
                assert!(formatted_output.contains("header title=EREADER DEMO code=PSAE maker=01 software-version=3"));
                assert!(formatted_output.contains("checksum-valid=yes"));
                assert!(formatted_output.contains("rom-size pristine-bytes=524288 visible-bytes=524288"));
                assert!(formatted_output.contains("save detected=none provisioned=Flash1M"));
                assert!(formatted_output.contains("hardware detected-rtc=no provisioned-rtc=no e-reader=yes"));
                assert!(formatted_output.contains("required-hardware features=EReader"));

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

        assert!(formatted_output.contains("Completion target reached: yes."));
        assert!(formatted_output.contains("Published frames: 1."));
        assert!(formatted_output.contains("\nframe-publication-batch session=0 step=0 completed-frame-publications=1 consoles=1 digest=0x"));
        assert!(
            formatted_output
                .contains("\nframe-publication session=0 step=0 console=0 kind=GameBoyAdvance handoffs=1 frame=0 scanlines=160 digest=0x9069F142270E7D45")
        );
    }

    #[test]
    fn run_headless_app_with_arguments_reports_final_diagnostics_without_frame_publication_lines_for_diagnostic_runs() {
        let formatted_output = run_headless_app_with_arguments(&["--diagnostic-report".to_owned()])
            .unwrap()
            .unwrap();

        assert!(formatted_output.contains("Completion target reached: yes."));
        assert!(formatted_output.contains("Published frames: 1."));
        assert!(!formatted_output.contains("\nframe-publication-batch "));
        assert!(!formatted_output.contains("\nframe-publication "));
        assert!(formatted_output.contains("\nfinal-media session=0 console=0 kind=GameBoyAdvance"));
        assert!(formatted_output.contains("display(dispcnt=0x0080,mode=0,frame=0,blank=1"));
    }

    #[test]
    fn run_headless_app_with_arguments_reports_when_a_frame_target_stops_at_the_session_step_limit() {
        let formatted_output = run_headless_app_with_arguments(&[
            "gba-linked-run".to_owned(),
            "--completed-frame-publications".to_owned(),
            "2".to_owned(),
            "--max-session-steps".to_owned(),
            "1".to_owned(),
        ])
        .unwrap()
        .unwrap();

        assert!(formatted_output.contains("Dolrus headless linked-session run completed."));
        assert!(formatted_output.contains("Completion target reached: no."));
        assert!(formatted_output.contains("Published frames: 1."));
        assert!(formatted_output.contains("Session steps: 1."));
    }

    #[test]
    fn run_headless_app_with_arguments_writes_an_html_viewer_artifact_for_a_completed_frame_run() {
        std::thread::Builder::new()
            .name("app-headless-main-html-viewer-artifact-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("html-viewer-artifact");
                let html_output_file_path = temporary_directory.join("captures").join("linked-session.html");
                let arguments = vec![
                    "gba-linked-run".to_owned(),
                    "--render-html-file".to_owned(),
                    html_output_file_path.display().to_string(),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();
                let html_document = fs::read_to_string(&html_output_file_path).unwrap();

                assert!(formatted_output.contains("Dolrus headless linked-session run completed."));
                assert!(formatted_output.contains("Published frames: 1."));
                assert!(formatted_output.contains(&format!("\nhtml-viewer-output path={}", html_output_file_path.display())));
                assert!(html_document.contains("Dolrus GBA Session Viewer"));
                assert!(html_document.contains("data-console-count=\"1\""));
                assert!(html_document.contains("console-canvas-0"));

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_writes_a_bitmap_artifact_for_a_completed_frame_run() {
        std::thread::Builder::new()
            .name("app-headless-main-bitmap-artifact-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("bitmap-artifact");
                let bitmap_output_file_path = temporary_directory.join("captures").join("linked-session.bmp");
                let arguments = vec![
                    "gba-linked-run".to_owned(),
                    "--render-bitmap-file".to_owned(),
                    bitmap_output_file_path.display().to_string(),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();
                let bitmap_bytes = fs::read(&bitmap_output_file_path).unwrap();

                assert!(formatted_output.contains("Dolrus headless linked-session run completed."));
                assert!(formatted_output.contains("Published frames: 1."));
                assert!(formatted_output.contains(&format!("\nbitmap-output path={}", bitmap_output_file_path.display())));
                assert_eq!(&bitmap_bytes[..2], b"BM");
                assert_eq!(read_bmp_dimension(&bitmap_bytes, 18), 240);
                assert_eq!(read_bmp_dimension(&bitmap_bytes, 22), GBA_BITMAP_CAPTURE_CONSOLE_TILE_HEIGHT as i32);

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_can_write_html_and_bitmap_artifacts_in_the_same_completed_frame_run() {
        std::thread::Builder::new()
            .name("app-headless-main-combined-artifact-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("combined-artifact");
                let html_output_file_path = temporary_directory.join("captures").join("linked-session.html");
                let bitmap_output_file_path = temporary_directory.join("captures").join("linked-session.bmp");
                let arguments = vec![
                    "gba-linked-run".to_owned(),
                    "--render-html-file".to_owned(),
                    html_output_file_path.display().to_string(),
                    "--render-bitmap-file".to_owned(),
                    bitmap_output_file_path.display().to_string(),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();
                let html_document = fs::read_to_string(&html_output_file_path).unwrap();
                let bitmap_bytes = fs::read(&bitmap_output_file_path).unwrap();

                assert!(formatted_output.contains("Dolrus headless linked-session run completed."));
                assert!(formatted_output.contains("Published frames: 1."));
                assert!(formatted_output.contains(&format!("\nhtml-viewer-output path={}", html_output_file_path.display())));
                assert!(formatted_output.contains(&format!("\nbitmap-output path={}", bitmap_output_file_path.display())));
                assert!(html_document.contains("Dolrus GBA Session Viewer"));
                assert!(html_document.contains("data-console-count=\"1\""));
                assert_eq!(&bitmap_bytes[..2], b"BM");
                assert_eq!(read_bmp_dimension(&bitmap_bytes, 18), 240);
                assert_eq!(read_bmp_dimension(&bitmap_bytes, 22), GBA_BITMAP_CAPTURE_CONSOLE_TILE_HEIGHT as i32);

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_writes_an_html_viewer_artifact_for_a_visible_frame_run() {
        std::thread::Builder::new()
            .name("app-headless-main-html-viewer-visible-frame-artifact-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("html-viewer-visible-frame-artifact");
                let multiboot_ewram_file_path = temporary_directory.join("mode-3-visible.mb");
                let html_output_file_path = temporary_directory
                    .join("captures")
                    .join("linked-visible-session.html");

                fs::write(&multiboot_ewram_file_path, build_mode_3_visible_frame_multiboot_payload()).unwrap();

                let arguments = vec![
                    "gba-linked-run".to_owned(),
                    "--visible-frame-publications".to_owned(),
                    "1".to_owned(),
                    "--multiboot-ewram-file".to_owned(),
                    format!("0={}", multiboot_ewram_file_path.display()),
                    "--render-html-file".to_owned(),
                    html_output_file_path.display().to_string(),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();
                let html_document = fs::read_to_string(&html_output_file_path).unwrap();

                assert!(formatted_output.contains("Dolrus headless linked-session run completed."));
                assert!(formatted_output.contains("Completion target reached: yes."));
                assert!(formatted_output.contains("Published frames: 1."));
                assert!(formatted_output.contains(&format!("\nhtml-viewer-output path={}", html_output_file_path.display())));
                assert!(html_document.contains("Dolrus GBA Session Viewer"));
                assert!(html_document.contains("data-console-count=\"1\""));
                assert!(html_document.contains("console-canvas-0"));
                assert!(html_document.contains("Frame 0"));
                assert!(html_document.contains("Uint8ClampedArray(["));

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_can_open_the_rendered_html_viewer_after_a_visible_frame_run() {
        std::thread::Builder::new()
            .name("app-headless-main-html-viewer-open-visible-frame-artifact-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("html-viewer-open-visible-frame-artifact");
                let multiboot_ewram_file_path = temporary_directory.join("mode-3-visible.mb");
                let html_output_file_path = temporary_directory
                    .join("captures")
                    .join("linked-visible-session.html");
                let opened_html_viewer_paths = Arc::new(Mutex::new(Vec::new()));
                let opened_html_viewer_paths_for_launcher = Arc::clone(&opened_html_viewer_paths);

                fs::write(&multiboot_ewram_file_path, build_mode_3_visible_frame_multiboot_payload()).unwrap();

                let arguments = vec![
                    "gba-linked-run".to_owned(),
                    "--visible-frame-publications".to_owned(),
                    "1".to_owned(),
                    "--multiboot-ewram-file".to_owned(),
                    format!("0={}", multiboot_ewram_file_path.display()),
                    "--render-html-file".to_owned(),
                    html_output_file_path.display().to_string(),
                    "--open-html-viewer".to_owned(),
                ];

                let formatted_output = run_headless_app_with_arguments_and_working_directory_and_html_viewer_opener(
                    &arguments,
                    &temporary_directory,
                    |launcher_working_directory, rendered_html_viewer_file_path| {
                        assert_eq!(launcher_working_directory, temporary_directory.as_path());
                        assert_eq!(rendered_html_viewer_file_path, html_output_file_path.as_path());
                        opened_html_viewer_paths_for_launcher
                            .lock()
                            .unwrap()
                            .push(rendered_html_viewer_file_path.to_path_buf());
                        Ok(rendered_html_viewer_file_path.to_path_buf())
                    },
                )
                .unwrap()
                .unwrap();
                let opened_html_viewer_paths = opened_html_viewer_paths.lock().unwrap();

                assert!(formatted_output.contains("Dolrus headless linked-session run completed."));
                assert!(formatted_output.contains(&format!("\nhtml-viewer-output path={}", html_output_file_path.display())));
                assert!(formatted_output.contains(&format!("\nhtml-viewer-opened path={}", html_output_file_path.display())));
                assert_eq!(opened_html_viewer_paths.as_slice(), &[html_output_file_path.clone()]);

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_writes_a_mode_3_bitmap_artifact_using_direct_bitmap_colors() {
        std::thread::Builder::new()
            .name("app-headless-main-bitmap-mode-3-visible-frame-artifact-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("bitmap-mode-3-visible-frame-artifact");
                let multiboot_ewram_file_path = temporary_directory.join("mode-3-visible.mb");
                let bitmap_output_file_path = temporary_directory
                    .join("captures")
                    .join("linked-mode-3-visible-session.bmp");

                fs::write(&multiboot_ewram_file_path, build_mode_3_visible_frame_multiboot_payload()).unwrap();

                let arguments = vec![
                    "gba-linked-run".to_owned(),
                    "--visible-frame-publications".to_owned(),
                    "2".to_owned(),
                    "--multiboot-ewram-file".to_owned(),
                    format!("0={}", multiboot_ewram_file_path.display()),
                    "--render-bitmap-file".to_owned(),
                    bitmap_output_file_path.display().to_string(),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();
                let bitmap_bytes = fs::read(&bitmap_output_file_path).unwrap();
                let bitmap_width = read_bmp_dimension(&bitmap_bytes, 18) as usize;
                let bitmap_height = read_bmp_dimension(&bitmap_bytes, 22) as usize;
                let pixel_data_offset = u32::from_le_bytes(bitmap_bytes[10..14].try_into().unwrap()) as usize;
                let pixel_data = &bitmap_bytes[pixel_data_offset..];

                assert!(formatted_output.contains("Dolrus headless linked-session run completed."));
                assert!(formatted_output.contains("Completion target reached: yes."));
                assert!(formatted_output.contains("Published frames: 2."));
                assert!(formatted_output.contains(&format!("\nbitmap-output path={}", bitmap_output_file_path.display())));
                assert_eq!(&bitmap_bytes[..2], b"BM");
                assert_eq!(bitmap_width, 240);
                assert_eq!(bitmap_height, GBA_BITMAP_CAPTURE_CONSOLE_TILE_HEIGHT);
                assert_eq!(
                    read_bgra_pixel(pixel_data, bitmap_width, bitmap_height, 0, GBA_BITMAP_CAPTURE_BANNER_HEIGHT),
                    [0x00, 0x00, 0xFF, 0xFF]
                );
                assert_eq!(
                    read_bgra_pixel(pixel_data, bitmap_width, bitmap_height, 1, GBA_BITMAP_CAPTURE_BANNER_HEIGHT),
                    [0x00, 0x00, 0x00, 0xFF]
                );

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_writes_a_mode_4_bitmap_artifact_using_the_selected_frame_and_palette() {
        std::thread::Builder::new()
            .name("app-headless-main-bitmap-mode-4-visible-frame-artifact-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("bitmap-mode-4-visible-frame-artifact");
                let multiboot_ewram_file_path = temporary_directory.join("mode-4-visible.mb");
                let bitmap_output_file_path = temporary_directory
                    .join("captures")
                    .join("linked-mode-4-visible-session.bmp");

                fs::write(&multiboot_ewram_file_path, build_mode_4_visible_frame_multiboot_payload()).unwrap();

                let arguments = vec![
                    "gba-linked-run".to_owned(),
                    "--visible-frame-publications".to_owned(),
                    "2".to_owned(),
                    "--multiboot-ewram-file".to_owned(),
                    format!("0={}", multiboot_ewram_file_path.display()),
                    "--render-bitmap-file".to_owned(),
                    bitmap_output_file_path.display().to_string(),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();
                let bitmap_bytes = fs::read(&bitmap_output_file_path).unwrap();
                let bitmap_width = read_bmp_dimension(&bitmap_bytes, 18) as usize;
                let bitmap_height = read_bmp_dimension(&bitmap_bytes, 22) as usize;
                let pixel_data_offset = u32::from_le_bytes(bitmap_bytes[10..14].try_into().unwrap()) as usize;
                let pixel_data = &bitmap_bytes[pixel_data_offset..];

                assert!(formatted_output.contains("Dolrus headless linked-session run completed."));
                assert!(formatted_output.contains("Completion target reached: yes."));
                assert!(formatted_output.contains("Published frames: 2."));
                assert!(formatted_output.contains(&format!("\nbitmap-output path={}", bitmap_output_file_path.display())));
                assert_eq!(&bitmap_bytes[..2], b"BM");
                assert_eq!(bitmap_width, 240);
                assert_eq!(bitmap_height, GBA_BITMAP_CAPTURE_CONSOLE_TILE_HEIGHT);
                assert_eq!(
                    read_bgra_pixel(pixel_data, bitmap_width, bitmap_height, 0, GBA_BITMAP_CAPTURE_BANNER_HEIGHT),
                    [0x00, 0x00, 0xFF, 0xFF]
                );
                assert_eq!(
                    read_bgra_pixel(pixel_data, bitmap_width, bitmap_height, 1, GBA_BITMAP_CAPTURE_BANNER_HEIGHT),
                    [0x00, 0x00, 0x00, 0xFF]
                );

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_writes_a_mode_5_bitmap_artifact_respecting_bitmap_bounds() {
        std::thread::Builder::new()
            .name("app-headless-main-bitmap-mode-5-visible-frame-artifact-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("bitmap-mode-5-visible-frame-artifact");
                let multiboot_ewram_file_path = temporary_directory.join("mode-5-visible.mb");
                let bitmap_output_file_path = temporary_directory
                    .join("captures")
                    .join("linked-mode-5-visible-session.bmp");

                fs::write(&multiboot_ewram_file_path, build_mode_5_visible_frame_multiboot_payload()).unwrap();

                let arguments = vec![
                    "gba-linked-run".to_owned(),
                    "--visible-frame-publications".to_owned(),
                    "2".to_owned(),
                    "--multiboot-ewram-file".to_owned(),
                    format!("0={}", multiboot_ewram_file_path.display()),
                    "--render-bitmap-file".to_owned(),
                    bitmap_output_file_path.display().to_string(),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();
                let bitmap_bytes = fs::read(&bitmap_output_file_path).unwrap();
                let bitmap_width = read_bmp_dimension(&bitmap_bytes, 18) as usize;
                let bitmap_height = read_bmp_dimension(&bitmap_bytes, 22) as usize;
                let pixel_data_offset = u32::from_le_bytes(bitmap_bytes[10..14].try_into().unwrap()) as usize;
                let pixel_data = &bitmap_bytes[pixel_data_offset..];

                assert!(formatted_output.contains("Dolrus headless linked-session run completed."));
                assert!(formatted_output.contains("Completion target reached: yes."));
                assert!(formatted_output.contains("Published frames: 2."));
                assert!(formatted_output.contains(&format!("\nbitmap-output path={}", bitmap_output_file_path.display())));
                assert_eq!(&bitmap_bytes[..2], b"BM");
                assert_eq!(bitmap_width, 240);
                assert_eq!(bitmap_height, GBA_BITMAP_CAPTURE_CONSOLE_TILE_HEIGHT);
                assert_eq!(
                    read_bgra_pixel(pixel_data, bitmap_width, bitmap_height, 0, GBA_BITMAP_CAPTURE_BANNER_HEIGHT),
                    [0xFF, 0x00, 0x00, 0xFF]
                );
                assert_eq!(
                    read_bgra_pixel(pixel_data, bitmap_width, bitmap_height, 160, GBA_BITMAP_CAPTURE_BANNER_HEIGHT),
                    [0x00, 0x00, 0x00, 0xFF]
                );
                assert_eq!(
                    read_bgra_pixel(pixel_data, bitmap_width, bitmap_height, 0, GBA_BITMAP_CAPTURE_BANNER_HEIGHT + 128),
                    [0x00, 0x00, 0x00, 0xFF]
                );

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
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
    fn run_headless_app_with_arguments_defaults_repo_game_library_saves_to_same_writeback_path() {
        std::thread::Builder::new()
            .name("app-headless-main-game-library-save-default-writeback-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_repository_root = create_temporary_repository_layout("game-library-save-default-writeback");
                let working_directory = temporary_repository_root.join("dolrus");
                let cartridge_rom_file_path = temporary_repository_root
                    .join("game_library")
                    .join("gba")
                    .join("Mario & Luigi - Superstar Saga (USA).gba");
                let cartridge_save_file_path = temporary_repository_root
                    .join("game_library")
                    .join("gba")
                    .join("Mario & Luigi - Superstar Saga (USA).sav");

                let mut cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
                let mut cartridge_save_bytes = vec![0xFF; 0x0000_8000];
                cartridge_rom_bytes[0x0100..0x0106].copy_from_slice(b"SRAM_V");
                cartridge_save_bytes[0x1234] = 0x5A;
                cartridge_save_bytes[0x7FFF] = 0xC3;

                fs::write(&cartridge_rom_file_path, &cartridge_rom_bytes).unwrap();
                fs::write(&cartridge_save_file_path, &cartridge_save_bytes).unwrap();

                let formatted_output = run_headless_app_with_arguments_and_working_directory(
                    &[
                        "gba-linked-run".to_owned(),
                        "--completed-frame-publications".to_owned(),
                        "0".to_owned(),
                        "--game-library-gba-rom".to_owned(),
                        "0=Mario & Luigi - Superstar Saga (USA)".to_owned(),
                        "--game-library-gba-save".to_owned(),
                        "0".to_owned(),
                    ],
                    &working_directory,
                )
                .unwrap()
                .unwrap();

                assert!(formatted_output.contains("Program load reports: 1."));
                assert!(formatted_output.contains("Cartridge save write-backs: 1."));
                assert_eq!(fs::read(&cartridge_save_file_path).unwrap(), cartridge_save_bytes);

                fs::remove_dir_all(&temporary_repository_root).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_writes_advanced_rtc_backed_cartridge_save_output_files_after_stepping() {
        const GBA_RTC_SECOND_CYCLE_COUNT: u32 = 16_777_216;

        std::thread::Builder::new()
            .name("app-headless-main-rtc-cartridge-save-writeback-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("rtc-save-writeback");
                let cartridge_rom_file_path = temporary_directory.join("console-0-rtc.gba");
                let cartridge_save_file_path = temporary_directory.join("console-0-rtc.sav");
                let cartridge_save_output_file_path = temporary_directory.join("console-0-rtc-output.sav");

                let initial_rtc_time_bytes = [0x00, 0x01, 0x01, 0x06, 0x00, 0x00, 0x00];
                let advanced_rtc_time_bytes = [0x00, 0x01, 0x01, 0x06, 0x00, 0x00, 0x01];
                let mut cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
                cartridge_rom_bytes[0x0100..0x0109].copy_from_slice(b"FLASH1M_V");
                cartridge_rom_bytes[0x0120..0x0128].copy_from_slice(b"SIIRTC_V");

                let mut initial_cartridge_save_bytes = vec![0xFF; 0x0002_0000];
                initial_cartridge_save_bytes.extend_from_slice(&initial_rtc_time_bytes);
                initial_cartridge_save_bytes.push(0x40);
                initial_cartridge_save_bytes.extend_from_slice(&0u64.to_le_bytes());

                fs::write(&cartridge_rom_file_path, &cartridge_rom_bytes).unwrap();
                fs::write(&cartridge_save_file_path, &initial_cartridge_save_bytes).unwrap();

                let formatted_output = run_headless_app_with_arguments(&[
                    "gba-linked-step-batch".to_owned(),
                    "--cycles-per-step".to_owned(),
                    GBA_RTC_SECOND_CYCLE_COUNT.to_string(),
                    "--session-steps".to_owned(),
                    "1".to_owned(),
                    "--cartridge-rom-file".to_owned(),
                    format!("0={}", cartridge_rom_file_path.display()),
                    "--cartridge-save-file".to_owned(),
                    format!("0={}", cartridge_save_file_path.display()),
                    "--cartridge-save-output-file".to_owned(),
                    format!("0={}", cartridge_save_output_file_path.display()),
                ])
                .unwrap()
                .unwrap();

                let written_save_bytes = fs::read(&cartridge_save_output_file_path).unwrap();

                assert!(formatted_output.contains("Program load reports: 1."));
                assert!(formatted_output.contains("Session steps: 1."));
                assert!(formatted_output.contains("Cartridge save write-backs: 1."));
                assert_eq!(written_save_bytes.len(), 0x0002_0010);
                assert_eq!(&written_save_bytes[0x0002_0000..0x0002_0007], &advanced_rtc_time_bytes);
                assert_eq!(written_save_bytes[0x0002_0007], 0x40);
                assert_eq!(&written_save_bytes[0x0002_0008..0x0002_0010], &0u64.to_le_bytes());

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_writes_advanced_rtc_backed_step_scoped_save_output_files_after_elapsed_stepping() {
        const GBA_RTC_SECOND_CYCLE_COUNT: u32 = 16_777_216;

        std::thread::Builder::new()
            .name("app-headless-main-rtc-step-save-writeback-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("rtc-step-save-writeback");
                let cartridge_rom_file_path = temporary_directory.join("console-0-rtc.gba");
                let cartridge_save_file_path = temporary_directory.join("console-0-rtc.sav");
                let cartridge_step_save_output_file_path = temporary_directory.join("console-0-rtc-step-1-output.sav");

                let initial_rtc_time_bytes = [0x00, 0x01, 0x01, 0x06, 0x00, 0x00, 0x00];
                let step_captured_rtc_time_bytes = [0x00, 0x01, 0x01, 0x06, 0x00, 0x00, 0x01];
                let mut cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
                cartridge_rom_bytes[0x0100..0x0109].copy_from_slice(b"FLASH1M_V");
                cartridge_rom_bytes[0x0120..0x0128].copy_from_slice(b"SIIRTC_V");

                let mut initial_cartridge_save_bytes = vec![0xFF; 0x0002_0000];
                initial_cartridge_save_bytes.extend_from_slice(&initial_rtc_time_bytes);
                initial_cartridge_save_bytes.push(0x40);
                initial_cartridge_save_bytes.extend_from_slice(&0u64.to_le_bytes());

                fs::write(&cartridge_rom_file_path, &cartridge_rom_bytes).unwrap();
                fs::write(&cartridge_save_file_path, &initial_cartridge_save_bytes).unwrap();

                let formatted_output = run_headless_app_with_arguments(&[
                    "gba-linked-step-batch".to_owned(),
                    "--cycles-per-step".to_owned(),
                    GBA_RTC_SECOND_CYCLE_COUNT.to_string(),
                    "--session-steps".to_owned(),
                    "2".to_owned(),
                    "--detailed-report".to_owned(),
                    "--cartridge-rom-file".to_owned(),
                    format!("0={}", cartridge_rom_file_path.display()),
                    "--cartridge-save-file".to_owned(),
                    format!("0={}", cartridge_save_file_path.display()),
                    "--cartridge-save-output-file-step".to_owned(),
                    format!("0=1={}", cartridge_step_save_output_file_path.display()),
                ])
                .unwrap()
                .unwrap();

                let written_save_bytes = fs::read(&cartridge_step_save_output_file_path).unwrap();

                assert!(formatted_output.contains("Program load reports: 1."));
                assert!(formatted_output.contains("Session steps: 2."));
                assert!(formatted_output.contains("Cartridge save write-backs: 1."));
                assert!(formatted_output.contains("\ncartridge-save-writeback session=0 step=1 console=0 kind=GameBoyAdvance bytes=131088"));
                assert!(formatted_output.contains("provisioned_hardware=RtcBackedGpio"));
                assert!(formatted_output.contains("rtc-control=0x40"));
                assert!(formatted_output.contains("rtc-date=2000-01-01"));
                assert!(formatted_output.contains("rtc-weekday=6"));
                assert!(formatted_output.contains("rtc-time=00:00:01"));
                assert!(formatted_output.contains("\nfinal-media session=0 console=0 kind=GameBoyAdvance"));
                assert!(formatted_output.contains("rtc-time=00:00:02"));
                assert_eq!(written_save_bytes.len(), 0x0002_0010);
                assert_eq!(&written_save_bytes[0x0002_0000..0x0002_0007], &step_captured_rtc_time_bytes);
                assert_eq!(written_save_bytes[0x0002_0007], 0x40);
                assert_eq!(&written_save_bytes[0x0002_0008..0x0002_0010], &0u64.to_le_bytes());

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_writes_advanced_rtc_backed_repo_game_library_step_save_output_files_after_elapsed_stepping() {
        const GBA_RTC_SECOND_CYCLE_COUNT: u32 = 16_777_216;

        std::thread::Builder::new()
            .name("app-headless-main-rtc-game-library-step-save-writeback-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_repository_root = create_temporary_repository_layout("rtc-game-library-step-save-writeback");
                let working_directory = temporary_repository_root.join("dolrus");
                let cartridge_rom_file_path = temporary_repository_root
                    .join("game_library")
                    .join("gba")
                    .join("Golden Sun.gba");
                let cartridge_save_file_path = temporary_repository_root
                    .join("game_library")
                    .join("gba")
                    .join("Golden Sun.sav");

                let initial_rtc_time_bytes = [0x00, 0x01, 0x01, 0x06, 0x00, 0x00, 0x00];
                let step_captured_rtc_time_bytes = [0x00, 0x01, 0x01, 0x06, 0x00, 0x00, 0x01];
                let mut cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
                cartridge_rom_bytes[0x0100..0x0109].copy_from_slice(b"FLASH1M_V");
                cartridge_rom_bytes[0x0120..0x0128].copy_from_slice(b"SIIRTC_V");

                let mut initial_cartridge_save_bytes = vec![0xFF; 0x0002_0000];
                initial_cartridge_save_bytes.extend_from_slice(&initial_rtc_time_bytes);
                initial_cartridge_save_bytes.push(0x40);
                initial_cartridge_save_bytes.extend_from_slice(&0u64.to_le_bytes());

                fs::write(&cartridge_rom_file_path, &cartridge_rom_bytes).unwrap();
                fs::write(&cartridge_save_file_path, &initial_cartridge_save_bytes).unwrap();

                let formatted_output = run_headless_app_with_arguments_and_working_directory(
                    &[
                        "gba-linked-step-batch".to_owned(),
                        "--cycles-per-step".to_owned(),
                        GBA_RTC_SECOND_CYCLE_COUNT.to_string(),
                        "--session-steps".to_owned(),
                        "2".to_owned(),
                        "--detailed-report".to_owned(),
                        "--game-library-gba-rom".to_owned(),
                        "0=Golden Sun".to_owned(),
                        "--game-library-gba-save".to_owned(),
                        "0".to_owned(),
                        "--game-library-gba-save-output-step".to_owned(),
                        "0=1".to_owned(),
                    ],
                    &working_directory,
                )
                .unwrap()
                .unwrap();

                let written_save_bytes = fs::read(&cartridge_save_file_path).unwrap();

                assert!(formatted_output.contains("Program load reports: 1."));
                assert!(formatted_output.contains("Session steps: 2."));
                assert!(formatted_output.contains("Cartridge save write-backs: 1."));
                assert!(formatted_output.contains("\ncartridge-save-writeback session=0 step=1 console=0 kind=GameBoyAdvance bytes=131088"));
                assert!(formatted_output.contains("provisioned_hardware=RtcBackedGpio"));
                assert!(formatted_output.contains("rtc-control=0x40"));
                assert!(formatted_output.contains("rtc-date=2000-01-01"));
                assert!(formatted_output.contains("rtc-weekday=6"));
                assert!(formatted_output.contains("rtc-time=00:00:01"));
                assert!(formatted_output.contains("\nfinal-media session=0 console=0 kind=GameBoyAdvance"));
                assert!(formatted_output.contains("rtc-time=00:00:02"));
                assert_eq!(written_save_bytes.len(), 0x0002_0010);
                assert_eq!(&written_save_bytes[0x0002_0000..0x0002_0007], &step_captured_rtc_time_bytes);
                assert_eq!(written_save_bytes[0x0002_0007], 0x40);
                assert_eq!(&written_save_bytes[0x0002_0008..0x0002_0010], &0u64.to_le_bytes());

                fs::remove_dir_all(&temporary_repository_root).unwrap();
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
                    "\nload-report session=0 console=0 kind=GameBoyAdvance boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,save=Eeprom(detected=none),loaded_save_bytes=512,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid)"
                ));

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_reports_loaded_save_bytes_for_repo_game_library_roms() {
        std::thread::Builder::new()
            .name("app-headless-main-repo-game-library-save-load-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_repository_root = create_temporary_repository_layout("repo-game-library-save-load");
                let working_directory = temporary_repository_root.join("dolrus");
                let cartridge_rom_file_path = temporary_repository_root.join("game_library").join("gba").join("Golden Sun.gba");
                let cartridge_save_file_path = temporary_repository_root.join("game_library").join("gba").join("Golden Sun.sav");
                let mut cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);

                cartridge_rom_bytes[0x0100..0x0109].copy_from_slice(b"FLASH1M_V");
                fs::write(&cartridge_rom_file_path, cartridge_rom_bytes).unwrap();
                fs::write(&cartridge_save_file_path, vec![0xFF; 0x0002_0000]).unwrap();

                let formatted_output = run_headless_app_with_arguments_and_working_directory(
                    &[
                        "gba-linked-run".to_owned(),
                        "--completed-frame-publications".to_owned(),
                        "0".to_owned(),
                        "--detailed-report".to_owned(),
                        "--game-library-gba-rom".to_owned(),
                        "0=Golden Sun".to_owned(),
                        "--game-library-gba-save".to_owned(),
                        "0".to_owned(),
                    ],
                    &working_directory,
                )
                .unwrap()
                .unwrap();

                assert!(formatted_output.contains("Program load reports: 1."));
                assert!(formatted_output.contains(
                    "\nload-report session=0 console=0 kind=GameBoyAdvance boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,save=Flash1M,loaded_save_bytes=131072,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid)"
                ));

                fs::remove_dir_all(&temporary_repository_root).unwrap();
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
        assert!(
            formatted_output
                .contains("\ninput-update session=0 step=0 console=0 kind=GameBoyAdvance pressed-keys=0x0001 pressed-keys-labels=A keypad-irq-requested=false")
        );
        assert!(
            formatted_output.contains(
                "\ninput-update session=0 step=1 console=0 kind=GameBoyAdvance pressed-keys=0x0000 pressed-keys-labels=NONE keypad-irq-requested=false"
            )
        );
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
    fn run_headless_app_with_arguments_reports_non_transfer_joybus_packets_while_transfer_host_work_remains_blocked() {
        std::thread::Builder::new()
            .name("app-headless-main-non-transfer-joybus-blocked-host-work-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("joybus-non-transfer-blocked-host-work");
                let cartridge_rom_file_path = temporary_directory.join("console-0.gba");

                fs::write(&cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();

                for (command, packet_line_prefix) in [
                    (
                        GbaGameBoyPlayerJoybusCommand::Reset,
                        "\njoybus-packet-update session=0 step=0 console=0 kind=GameBoyAdvance command=Reset",
                    ),
                    (
                        GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x5566_7788 },
                        "\njoybus-packet-update session=0 step=0 console=0 kind=GameBoyAdvance command=Receive(0x55667788)",
                    ),
                ] {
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
                        format!("0=0={}", format_joybus_packet_hex(command)),
                    ];

                    let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();
                    let packet_batch_line_index = formatted_output
                        .find("\njoybus-packet-batch session=0 step=0 packet-updates=1 consoles=1 digest=0x")
                        .unwrap();
                    let packet_line_index = formatted_output.find(packet_line_prefix).unwrap();
                    let waited_line_index = formatted_output
                        .find(
                            "\njoybus-wait session=0 step=0 pending-commands=1 serviced-commands=1 completed-frame-publications=0 first-frame=none last-frame=none"
                        )
                        .unwrap();
                    let blocked_line_index = formatted_output
                        .find("\njoybus-blocked session=0 step=0 console=0 kind=GameBoyAdvance command=Transfer")
                        .unwrap();
                    let serviced_line_index = formatted_output
                        .find("\njoybus-command session=0 step=0 console=0 kind=GameBoyAdvance command=Transfer response=TransferData(")
                        .unwrap();

                    assert!(formatted_output.contains("Program load reports: 1."));
                    assert!(formatted_output.contains("Applied JoyBus host transfer updates: 1."));
                    assert!(formatted_output.contains("Applied JoyBus packet updates: 1."));
                    assert!(formatted_output.contains("Serviced JoyBus commands: 1."));
                    assert!(formatted_output.contains("Blocked JoyBus waits: 1."));
                    assert!(packet_batch_line_index < packet_line_index);
                    assert!(packet_line_index < waited_line_index);
                    assert!(waited_line_index < blocked_line_index);
                    assert!(blocked_line_index < serviced_line_index);
                }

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

    fn create_temporary_media_directory(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_directory = std::env::temp_dir().join(format!("dolrus-app-headless-{test_name}-{}-{unique_suffix}", std::process::id()));

        if temporary_directory.exists() {
            fs::remove_dir_all(&temporary_directory).unwrap();
        }
        fs::create_dir_all(&temporary_directory).unwrap();

        temporary_directory
    }

    fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root = std::env::temp_dir().join(format!("dolrus-app-headless-repo-{test_name}-{}-{unique_suffix}", std::process::id()));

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

    fn read_bmp_dimension(
        bitmap_bytes: &[u8],
        start_index: usize,
    ) -> i32 {
        i32::from_le_bytes(bitmap_bytes[start_index..start_index + 4].try_into().unwrap())
    }

    fn read_bgra_pixel(
        pixel_data: &[u8],
        bitmap_width: usize,
        bitmap_height: usize,
        x: usize,
        y: usize,
    ) -> [u8; 4] {
        let bmp_row = bitmap_height.saturating_sub(y + 1);
        let pixel_index = (bmp_row * bitmap_width + x) * 4;

        pixel_data[pixel_index..pixel_index + 4].try_into().unwrap()
    }

    fn build_mode_3_visible_frame_multiboot_payload() -> Vec<u8> {
        build_halfword_store_multiboot_payload(&[
            (0x0400_0000, 0x0403),
            (0x0500_0000, 0x03E0),
            (0x0600_0000, 0x001F),
        ])
    }

    fn build_mode_4_visible_frame_multiboot_payload() -> Vec<u8> {
        build_halfword_store_multiboot_payload(&[
            (0x0400_0000, 0x0414),
            (0x0500_000E, 0x001F),
            (0x0600_A000, 0x0007),
        ])
    }

    fn build_mode_5_visible_frame_multiboot_payload() -> Vec<u8> {
        build_halfword_store_multiboot_payload(&[(0x0400_0000, 0x0405), (0x0600_0000, 0x7C00)])
    }

    fn build_halfword_store_multiboot_payload(halfword_writes: &[(u32, u16)]) -> Vec<u8> {
        let instruction_word_count = halfword_writes
            .len()
            .checked_mul(3)
            .and_then(|instruction_word_count| instruction_word_count.checked_add(1))
            .unwrap();
        let mut instruction_words = Vec::with_capacity(instruction_word_count);
        let mut literal_words = Vec::with_capacity(halfword_writes.len() * 2);

        for (write_index, (address, value)) in halfword_writes.iter().enumerate() {
            let address_instruction_word_index = write_index * 3;
            let value_instruction_word_index = address_instruction_word_index + 1;
            let address_literal_word_index = instruction_word_count + write_index * 2;
            let value_literal_word_index = address_literal_word_index + 1;

            instruction_words.push(build_arm_pc_relative_literal_load_opcode(
                0,
                address_instruction_word_index,
                address_literal_word_index,
            ));
            instruction_words.push(build_arm_pc_relative_literal_load_opcode(
                1,
                value_instruction_word_index,
                value_literal_word_index,
            ));
            instruction_words.push(0xE1C0_10B0);
            literal_words.push(*address);
            literal_words.push(u32::from(*value));
        }

        instruction_words.push(0xEAFF_FFFE);
        instruction_words
            .into_iter()
            .chain(literal_words)
            .flat_map(u32::to_le_bytes)
            .collect()
    }

    fn build_arm_pc_relative_literal_load_opcode(
        destination_register_index: u32,
        instruction_word_index: usize,
        literal_word_index: usize,
    ) -> u32 {
        let instruction_address = instruction_word_index * 4;
        let pc_visible_address = instruction_address + 8;
        let literal_address = literal_word_index * 4;
        let literal_offset = literal_address
            .checked_sub(pc_visible_address)
            .and_then(|literal_offset| u32::try_from(literal_offset).ok())
            .unwrap();

        debug_assert!(literal_offset <= 0x0FFF);
        0xE59F_0000 | (destination_register_index << 12) | literal_offset
    }

    fn format_joybus_packet_hex(command: GbaGameBoyPlayerJoybusCommand) -> String {
        let (command_packet, command_len) = command.encode();
        let mut formatted_packet = String::from("0x");

        for packet_byte in &command_packet[..command_len] {
            formatted_packet.push_str(&format!("{packet_byte:02X}"));
        }

        formatted_packet
    }
}
