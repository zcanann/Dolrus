mod headless_app_command;
mod headless_gba_linked_session_driver;
mod headless_gba_linked_session_output_formatter;
mod headless_gba_linked_session_program_load_files;
mod headless_gba_linked_session_runner;

use common_errors::DolrusError;
use common_logging::initialize_logging;

use crate::headless_app_command::{HeadlessAppCommand, HeadlessAppOutputDetail};
use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
use crate::headless_gba_linked_session_output_formatter::format_gba_linked_session_run_output;
use crate::headless_gba_linked_session_program_load_files::HeadlessGbaLinkedSessionProgramLoadFiles;
use crate::headless_gba_linked_session_runner::{
    HeadlessGbaLinkedSessionRunConfiguration, run_gba_linked_session_driver_on_emulation_thread, run_gba_linked_session_on_emulation_thread,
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
        } => run_gba_linked_session_command(configuration, output_detail, &program_load_files),
    }
}

fn run_gba_linked_session_command(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    output_detail: HeadlessAppOutputDetail,
    program_load_files: &HeadlessGbaLinkedSessionProgramLoadFiles,
) -> Result<Option<String>, DolrusError> {
    let run_mode = configuration.run_mode();
    let run_outcome = if program_load_files.has_program_load_files() {
        let owned_program_load_requests = program_load_files.load_program_requests(configuration.machine_count())?;
        let borrowed_program_load_requests = owned_program_load_requests
            .iter()
            .map(|owned_program_load_request| owned_program_load_request.as_program_load_request())
            .collect::<Vec<_>>();
        let linked_session_driver = HeadlessGbaLinkedSessionDriver::from_program_load_requests(configuration.session_id(), &borrowed_program_load_requests)?;

        run_gba_linked_session_driver_on_emulation_thread(configuration, linked_session_driver)?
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
                let temporary_directory =
                    create_temporary_media_directory("load-media");
                let bios_file_path = temporary_directory.join("gba_bios.bin");
                let cartridge_rom_file_path =
                    temporary_directory.join("game.gba");
                let multiboot_ewram_file_path =
                    temporary_directory.join("payload.mb");

                fs::write(&bios_file_path, vec![0u8; 0x0000_4000]).unwrap();
                fs::write(
                    &cartridge_rom_file_path,
                    build_test_cartridge_rom(0x0002_0000),
                )
                .unwrap();
                fs::write(
                    &multiboot_ewram_file_path,
                    0xE3A0_0001u32.to_le_bytes(),
                )
                .unwrap();

                let arguments = vec![
                    "gba-linked-run".to_owned(),
                    "--completed-frame-publications".to_owned(),
                    "0".to_owned(),
                    "--detailed-report".to_owned(),
                    "--bios-file".to_owned(),
                    format!("0={}", bios_file_path.display()),
                    "--cartridge-rom-file".to_owned(),
                    format!("1={}", cartridge_rom_file_path.display()),
                    "--multiboot-ewram-file".to_owned(),
                    format!("2={}", multiboot_ewram_file_path.display()),
                ];

                let formatted_output =
                    run_headless_app_with_arguments(&arguments)
                        .unwrap()
                        .unwrap();

                assert!(formatted_output.contains("Program load reports: 3."));
                assert!(formatted_output.contains(
                    "\nload-report session=0 console=0 kind=GameBoyAdvance boot=Bios firmware=Unknown(checksum=0x00000000) cartridge=none"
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
