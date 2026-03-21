mod headless_app_command;
mod headless_gba_linked_session_driver;
mod headless_gba_linked_session_driver_reporting;
mod headless_gba_linked_session_input_script;
mod headless_gba_linked_session_joybus_bootstrap;
mod headless_gba_linked_session_joybus_packet_script;
mod headless_gba_linked_session_output_formatter;
mod headless_gba_linked_session_program_load_files;
mod headless_gba_linked_session_run_execution;
mod headless_gba_linked_session_run_outcome;
mod headless_gba_linked_session_runner;

use common_errors::DolrusError;
use common_logging::initialize_logging;

use crate::headless_app_command::{HeadlessAppCommand, HeadlessAppOutputDetail};
use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
use crate::headless_gba_linked_session_input_script::HeadlessGbaLinkedSessionInputScript;
use crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrap;
use crate::headless_gba_linked_session_joybus_packet_script::HeadlessGbaLinkedSessionJoybusPacketScript;
use crate::headless_gba_linked_session_output_formatter::format_gba_linked_session_run_output;
use crate::headless_gba_linked_session_program_load_files::HeadlessGbaLinkedSessionProgramLoadFiles;
use crate::headless_gba_linked_session_runner::{
    HeadlessGbaLinkedSessionRunConfiguration, run_gba_linked_session_driver_on_emulation_thread_with_owner_configuration,
    run_gba_linked_session_on_emulation_thread, run_gba_linked_session_program_load_requests_on_emulation_thread_with_owner_configuration,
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
            input_script,
            joybus_bootstrap,
            joybus_packet_script,
        } => run_gba_linked_session_command(
            configuration,
            output_detail,
            &program_load_files,
            &input_script,
            &joybus_bootstrap,
            &joybus_packet_script,
        ),
    }
}

fn run_gba_linked_session_command(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    output_detail: HeadlessAppOutputDetail,
    program_load_files: &HeadlessGbaLinkedSessionProgramLoadFiles,
    input_script: &HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: &HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_packet_script: &HeadlessGbaLinkedSessionJoybusPacketScript,
) -> Result<Option<String>, DolrusError> {
    let run_mode = configuration.run_mode();
    let run_outcome = if program_load_files.has_program_load_files() || joybus_bootstrap.has_bootstrap_consoles() {
        let mut owned_program_load_requests = program_load_files.load_program_request_slots(configuration.machine_count())?;
        joybus_bootstrap.apply_synthesized_program_load_requests(&mut owned_program_load_requests)?;
        run_gba_linked_session_program_load_requests_on_emulation_thread_with_owner_configuration(
            configuration,
            owned_program_load_requests,
            input_script.clone(),
            joybus_bootstrap.clone(),
            joybus_packet_script.clone(),
        )?
    } else if input_script.has_pressed_keys_steps() || joybus_packet_script.has_joybus_packet_steps() {
        let linked_session_driver = HeadlessGbaLinkedSessionDriver::new(configuration.session_id(), configuration.machine_count())?;

        run_gba_linked_session_driver_on_emulation_thread_with_owner_configuration(
            configuration,
            linked_session_driver,
            input_script.clone(),
            joybus_bootstrap.clone(),
            joybus_packet_script.clone(),
        )?
    } else {
        run_gba_linked_session_on_emulation_thread(configuration)?
    };

    Ok(Some(format_gba_linked_session_run_output(run_mode, output_detail, &run_outcome)))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::run_headless_app_with_arguments;

    #[test]
    fn run_headless_app_with_arguments_loads_media_files_and_reports_boot_paths() {
        std::thread::Builder::new()
            .name("app-headless-main-load-media-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("load-media");
                let bios_file_path = temporary_directory.join("gba_bios.bin");
                let multiboot_ewram_file_path = temporary_directory.join("payload.mb");

                fs::write(&bios_file_path, vec![0u8; 0x0000_4000]).unwrap();
                fs::write(&multiboot_ewram_file_path, 0xE3A0_0001u32.to_le_bytes()).unwrap();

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
                assert!(
                    formatted_output
                        .contains("\nload-report session=0 console=0 kind=GameBoyAdvance boot=Bios firmware=Unknown(checksum=0x00000000) cartridge=none")
                );
                assert!(!formatted_output.contains("\nload-report session=0 console=1 kind=GameBoyAdvance"));
                assert!(formatted_output.contains("\nload-report session=0 console=2 kind=GameBoyAdvance boot=Multiboot firmware=none cartridge=none"));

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

                fs::write(&console_0_bios_file_path, vec![0u8; 0x0000_4000]).unwrap();
                fs::write(&console_0_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
                fs::write(&console_0_multiboot_file_path, 0xE3A0_0001u32.to_le_bytes()).unwrap();
                fs::write(&console_1_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
                fs::write(&console_1_multiboot_file_path, 0xE3A0_0002u32.to_le_bytes()).unwrap();
                fs::write(&console_2_multiboot_file_path, 0xE3A0_0003u32.to_le_bytes()).unwrap();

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
                    "\nload-report session=0 console=0 kind=GameBoyAdvance boot=Bios firmware=Unknown(checksum=0x00000000) cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid)"
                ));
                assert!(formatted_output.contains(
                    "\nload-report session=0 console=1 kind=GameBoyAdvance boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid)"
                ));
                assert!(formatted_output.contains(
                    "\nload-report session=0 console=2 kind=GameBoyAdvance boot=Multiboot firmware=none cartridge=none"
                ));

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

        assert_eq!(run_error.message(), "gba serial joybus commands require JoyBus mode, but current mode is Gpio");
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
                    "--joybus-bootstrap-console".to_owned(),
                    "0".to_owned(),
                    "--joybus-packet-step".to_owned(),
                    "0=0=0x00".to_owned(),
                    "--detailed-report".to_owned(),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();

                assert!(formatted_output.contains("Program load reports: 1."));
                assert!(formatted_output.contains("Applied JoyBus packet updates: 1."));
                assert!(formatted_output.contains("\nload-report session=0 console=0 kind=GameBoyAdvance boot=Multiboot firmware=none cartridge=none"));
                assert!(formatted_output.contains("\njoybus-packet-update session=0 step=0 console=0 kind=GameBoyAdvance command=Poll command-packet=0x00"));
                assert!(formatted_output.contains("response=Status("));
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_preserves_mixed_media_boot_precedence_while_bootstrapping_joybus_for_a_blank_console_packet_script() {
        std::thread::Builder::new()
            .name("app-headless-main-mixed-media-joybus-bootstrap-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("mixed-media-joybus-bootstrap");
                let console_0_bios_file_path = temporary_directory.join("console-0-bios.bin");
                let console_0_cartridge_rom_file_path = temporary_directory.join("console-0.gba");
                let console_0_multiboot_file_path = temporary_directory.join("console-0.mb");
                let console_1_cartridge_rom_file_path = temporary_directory.join("console-1.gba");
                let console_1_multiboot_file_path = temporary_directory.join("console-1.mb");

                fs::write(&console_0_bios_file_path, vec![0u8; 0x0000_4000]).unwrap();
                fs::write(&console_0_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
                fs::write(&console_0_multiboot_file_path, 0xE3A0_0001u32.to_le_bytes()).unwrap();
                fs::write(&console_1_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
                fs::write(&console_1_multiboot_file_path, 0xE3A0_0002u32.to_le_bytes()).unwrap();

                let arguments = vec![
                    "gba-linked-step-batch".to_owned(),
                    "--cycles-per-step".to_owned(),
                    "0".to_owned(),
                    "--session-steps".to_owned(),
                    "1".to_owned(),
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
                    "--joybus-bootstrap-console".to_owned(),
                    "2".to_owned(),
                    "--joybus-packet-step".to_owned(),
                    "2=0=0x00".to_owned(),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();

                assert!(formatted_output.contains("GBA consoles: 3."));
                assert!(formatted_output.contains("Program load reports: 3."));
                assert!(formatted_output.contains("Applied JoyBus packet updates: 1."));
                assert!(formatted_output.contains(
                    "\nload-report session=0 console=0 kind=GameBoyAdvance boot=Bios firmware=Unknown(checksum=0x00000000) cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid)"
                ));
                assert!(formatted_output.contains(
                    "\nload-report session=0 console=1 kind=GameBoyAdvance boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid)"
                ));
                assert!(formatted_output.contains(
                    "\nload-report session=0 console=2 kind=GameBoyAdvance boot=Multiboot firmware=none cartridge=none"
                ));
                assert!(formatted_output.contains(
                    "\njoybus-packet-update session=0 step=0 console=2 kind=GameBoyAdvance command=Poll command-packet=0x00"
                ));
                assert!(formatted_output.contains("response=Status("));

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_headless_app_with_arguments_preserves_multi_step_output_chronology_for_mixed_media_bootstrap_scripts() {
        std::thread::Builder::new()
            .name("app-headless-main-multi-step-mixed-media-joybus-bootstrap-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("multi-step-mixed-media-joybus-bootstrap");
                let console_0_bios_file_path = temporary_directory.join("console-0-bios.bin");
                let console_0_cartridge_rom_file_path = temporary_directory.join("console-0.gba");
                let console_0_multiboot_file_path = temporary_directory.join("console-0.mb");
                let console_1_cartridge_rom_file_path = temporary_directory.join("console-1.gba");
                let console_1_multiboot_file_path = temporary_directory.join("console-1.mb");

                fs::write(&console_0_bios_file_path, vec![0u8; 0x0000_4000]).unwrap();
                fs::write(&console_0_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
                fs::write(&console_0_multiboot_file_path, 0xE3A0_0001u32.to_le_bytes()).unwrap();
                fs::write(&console_1_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
                fs::write(&console_1_multiboot_file_path, 0xE3A0_0002u32.to_le_bytes()).unwrap();

                let arguments = vec![
                    "gba-linked-step-batch".to_owned(),
                    "--cycles-per-step".to_owned(),
                    "0".to_owned(),
                    "--session-steps".to_owned(),
                    "2".to_owned(),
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
                    "--joybus-bootstrap-console".to_owned(),
                    "2".to_owned(),
                    "--pressed-keys-step".to_owned(),
                    "1=0=0x0001".to_owned(),
                    "--pressed-keys-step".to_owned(),
                    "1=1=0x0000".to_owned(),
                    "--joybus-packet-step".to_owned(),
                    "2=0=0x00".to_owned(),
                    "--joybus-packet-step".to_owned(),
                    "2=1=0x00".to_owned(),
                ];

                let formatted_output = run_headless_app_with_arguments(&arguments).unwrap().unwrap();
                let step_0_input_line_index = formatted_output
                    .find("\ninput-update session=0 step=0 console=1 kind=GameBoyAdvance pressed-keys=0x0001 keypad-irq-requested=false")
                    .unwrap();
                let step_0_packet_line_index = formatted_output
                    .find("\njoybus-packet-update session=0 step=0 console=2 kind=GameBoyAdvance command=Poll command-packet=0x00")
                    .unwrap();
                let step_1_input_line_index = formatted_output
                    .find("\ninput-update session=0 step=1 console=1 kind=GameBoyAdvance pressed-keys=0x0000 keypad-irq-requested=false")
                    .unwrap();
                let step_1_packet_line_index = formatted_output
                    .rfind("\njoybus-packet-update session=0 step=1 console=2 kind=GameBoyAdvance command=Poll command-packet=0x00")
                    .unwrap();

                assert!(formatted_output.contains("GBA consoles: 3."));
                assert!(formatted_output.contains("Program load reports: 3."));
                assert!(formatted_output.contains("Applied input updates: 2."));
                assert!(formatted_output.contains("Applied JoyBus packet updates: 2."));
                assert!(formatted_output.contains("Published frames: 0."));
                assert!(formatted_output.contains("Session steps: 2."));
                assert!(formatted_output.contains(
                    "\nload-report session=0 console=0 kind=GameBoyAdvance boot=Bios firmware=Unknown(checksum=0x00000000) cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid)"
                ));
                assert!(formatted_output.contains(
                    "\nload-report session=0 console=1 kind=GameBoyAdvance boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid)"
                ));
                assert!(formatted_output.contains(
                    "\nload-report session=0 console=2 kind=GameBoyAdvance boot=Multiboot firmware=none cartridge=none"
                ));
                assert!(step_0_input_line_index < step_0_packet_line_index);
                assert!(step_0_packet_line_index < step_1_input_line_index);
                assert!(step_1_input_line_index < step_1_packet_line_index);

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

    fn build_test_cartridge_rom(rom_byte_count: usize) -> Vec<u8> {
        let mut rom_bytes = vec![0xFF; rom_byte_count];

        rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_0000u32.to_le_bytes());
        rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
        rom_bytes[0x00AC..0x00B0].copy_from_slice(b"ABCE");
        rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
        rom_bytes[0x00B2] = 0x96;
        rom_bytes[0x00B3] = 0x00;
        rom_bytes[0x00B4] = 0x00;
        rom_bytes[0x00B5..0x00BC].copy_from_slice(&[0x00; 7]);
        rom_bytes[0x00BC] = 3;
        rom_bytes[0x00BD] = compute_test_cartridge_complement_check(&rom_bytes);

        rom_bytes
    }

    fn compute_test_cartridge_complement_check(rom_bytes: &[u8]) -> u8 {
        let header_sum = rom_bytes[0x00A0..=0x00BC]
            .iter()
            .fold(0u8, |running_sum, byte_value| running_sum.wrapping_add(*byte_value));

        0u8.wrapping_sub(header_sum).wrapping_sub(0x19)
    }
}
