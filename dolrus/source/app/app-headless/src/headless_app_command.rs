#[path = "headless_app_command_gba_cartridge_inspection_parsing.rs"]
mod headless_app_command_gba_cartridge_inspection_parsing;
#[path = "headless_app_command_gba_linked_game_library_resolution.rs"]
mod headless_app_command_gba_linked_game_library_resolution;
#[path = "headless_app_command_gba_linked_parsing.rs"]
mod headless_app_command_gba_linked_parsing;
#[path = "headless_app_command_gba_linked_parsing_shared.rs"]
mod headless_app_command_gba_linked_parsing_shared;
#[path = "headless_app_command_gba_linked_wait_joybus_host_work_parsing.rs"]
mod headless_app_command_gba_linked_wait_joybus_host_work_parsing;
#[path = "headless_app_command_gc_wii_disc_boot_state_parsing.rs"]
mod headless_app_command_gc_wii_disc_boot_state_parsing;
#[path = "headless_app_command_gc_wii_disc_diagnostics_parsing.rs"]
mod headless_app_command_gc_wii_disc_diagnostics_parsing;
#[path = "headless_app_command_gc_wii_disc_inspection_parsing.rs"]
mod headless_app_command_gc_wii_disc_inspection_parsing;
#[path = "headless_app_command_gc_wii_disc_main_dol_step_parsing.rs"]
mod headless_app_command_gc_wii_disc_main_dol_step_parsing;
#[path = "headless_app_command_help.rs"]
mod headless_app_command_help;
#[path = "headless_app_command_parsing.rs"]
mod headless_app_command_parsing;

use common_errors::DolrusError;
use std::path::Path;

use self::headless_app_command_gba_cartridge_inspection_parsing::parse_gba_cartridge_inspect_arguments;
use self::headless_app_command_gba_linked_parsing::{parse_gba_linked_run_arguments, parse_gba_linked_step_batch_arguments};
use self::headless_app_command_gba_linked_wait_joybus_host_work_parsing::parse_gba_linked_wait_joybus_host_work_arguments;
use self::headless_app_command_gc_wii_disc_boot_state_parsing::parse_gc_wii_disc_boot_state_arguments;
use self::headless_app_command_gc_wii_disc_diagnostics_parsing::parse_gc_wii_disc_diagnostics_arguments;
use self::headless_app_command_gc_wii_disc_inspection_parsing::parse_gc_wii_disc_inspect_arguments;
use self::headless_app_command_gc_wii_disc_main_dol_step_parsing::parse_gc_wii_disc_main_dol_step_arguments;
use crate::headless_gba_cartridge_inspection::HeadlessGbaCartridgeInspectionRequest;
use crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles;
use crate::headless_gba_linked_session_cartridge_save_writeback_script::HeadlessGbaLinkedSessionCartridgeSaveWritebackScript;
use crate::headless_gba_linked_session_input_script::HeadlessGbaLinkedSessionInputScript;
use crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrap;
use crate::headless_gba_linked_session_joybus_host_transfer_script::HeadlessGbaLinkedSessionJoybusHostTransferScript;
use crate::headless_gba_linked_session_joybus_mode_script::HeadlessGbaLinkedSessionJoybusModeScript;
use crate::headless_gba_linked_session_joybus_packet_script::HeadlessGbaLinkedSessionJoybusPacketScript;
use crate::headless_gba_linked_session_program_load_files::HeadlessGbaLinkedSessionProgramLoadFiles;
use crate::headless_gba_linked_session_program_update_files::HeadlessGbaLinkedSessionProgramUpdateFiles;
use crate::headless_gba_linked_session_runner::HeadlessGbaLinkedSessionRunConfiguration;
use crate::headless_gc_wii_disc_boot_state::HeadlessGcWiiDiscBootStateRequest;
use crate::headless_gc_wii_disc_diagnostics::HeadlessGcWiiDiscDiagnosticsRequest;
use crate::headless_gc_wii_disc_inspection::HeadlessGcWiiDiscInspectionRequest;
use crate::headless_gc_wii_disc_main_dol_step::HeadlessGcWiiDiscMainDolStepRequest;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HeadlessAppOutputDetail {
    SummaryOnly,
    DiagnosticReport,
    DetailedReport,
}

impl HeadlessAppOutputDetail {
    pub(crate) const fn includes_detail_lines(self) -> bool {
        !matches!(self, Self::SummaryOnly)
    }

    pub(crate) const fn includes_frame_publication_lines(self) -> bool {
        matches!(self, Self::DetailedReport)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum HeadlessAppCommand {
    HelpRequested,
    BootGcWiiDiscState {
        boot_state_request: HeadlessGcWiiDiscBootStateRequest,
    },
    RunGcWiiDiscDiagnostics {
        diagnostics_request: HeadlessGcWiiDiscDiagnosticsRequest,
    },
    StepGcWiiDiscMainDol {
        step_request: HeadlessGcWiiDiscMainDolStepRequest,
    },
    InspectGcWiiDisc {
        inspection_request: HeadlessGcWiiDiscInspectionRequest,
    },
    InspectGbaCartridge {
        inspection_request: HeadlessGbaCartridgeInspectionRequest,
    },
    RunGbaLinkedSession {
        configuration: HeadlessGbaLinkedSessionRunConfiguration,
        output_detail: HeadlessAppOutputDetail,
        program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles,
        program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles,
        cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles,
        cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
        input_script: HeadlessGbaLinkedSessionInputScript,
        joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
        joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript,
        joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript,
        joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
    },
    RenderGbaLinkedSessionHtml {
        configuration: HeadlessGbaLinkedSessionRunConfiguration,
        output_detail: HeadlessAppOutputDetail,
        program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles,
        program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles,
        cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles,
        cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
        input_script: HeadlessGbaLinkedSessionInputScript,
        joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
        joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript,
        joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript,
        joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
        html_viewer_output_file_path: String,
        open_html_viewer_after_render: bool,
    },
    RenderGbaLinkedSessionBitmap {
        configuration: HeadlessGbaLinkedSessionRunConfiguration,
        output_detail: HeadlessAppOutputDetail,
        program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles,
        program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles,
        cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles,
        cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
        input_script: HeadlessGbaLinkedSessionInputScript,
        joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
        joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript,
        joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript,
        joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
        bitmap_output_file_path: String,
    },
    RenderGbaLinkedSessionArtifacts {
        configuration: HeadlessGbaLinkedSessionRunConfiguration,
        output_detail: HeadlessAppOutputDetail,
        program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles,
        program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles,
        cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles,
        cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
        input_script: HeadlessGbaLinkedSessionInputScript,
        joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
        joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript,
        joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript,
        joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
        html_viewer_output_file_path: String,
        open_html_viewer_after_render: bool,
        bitmap_output_file_path: String,
    },
}

impl HeadlessAppCommand {
    #[cfg(test)]
    pub(crate) fn parse(arguments: &[String]) -> Result<Self, DolrusError> {
        let working_directory =
            std::env::current_dir().map_err(|error| DolrusError::new(format!("app-headless could not determine the current working directory: {error}")))?;

        Self::parse_with_working_directory(arguments, &working_directory)
    }

    pub(crate) fn parse_with_working_directory(
        arguments: &[String],
        working_directory: &Path,
    ) -> Result<Self, DolrusError> {
        let Some(first_argument) = arguments.first() else {
            return Ok(default_gba_linked_run_command());
        };

        match first_argument.as_str() {
            "-h" | "--help" | "help" => Ok(Self::HelpRequested),
            "gc-wii-disc-boot-state" => parse_gc_wii_disc_boot_state_arguments(&arguments[1..], working_directory),
            "gc-wii-disc-diagnostics" => parse_gc_wii_disc_diagnostics_arguments(&arguments[1..], working_directory),
            "gc-wii-disc-main-dol-step" => parse_gc_wii_disc_main_dol_step_arguments(&arguments[1..], working_directory),
            "gc-wii-disc-inspect" => parse_gc_wii_disc_inspect_arguments(&arguments[1..], working_directory),
            "gba-cartridge-inspect" => parse_gba_cartridge_inspect_arguments(&arguments[1..], working_directory),
            "gba-linked-run" => parse_gba_linked_run_arguments(&arguments[1..], working_directory),
            "gba-linked-step-batch" => parse_gba_linked_step_batch_arguments(&arguments[1..], working_directory),
            "gba-linked-wait-joybus-host-work" => parse_gba_linked_wait_joybus_host_work_arguments(&arguments[1..], working_directory),
            _ if first_argument.starts_with('-') => parse_gba_linked_run_arguments(arguments, working_directory),
            _ => Err(DolrusError::new(format!("app-headless does not recognize command '{}'", first_argument))),
        }
    }

    pub(crate) fn help_text() -> String {
        headless_app_command_help::format_headless_app_help_text()
    }
}

fn default_gba_linked_run_command() -> HeadlessAppCommand {
    build_gba_linked_session_command(
        HeadlessGbaLinkedSessionRunConfiguration::default(),
        HeadlessAppOutputDetail::SummaryOnly,
        HeadlessGbaLinkedSessionProgramLoadFiles::default(),
        HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
        HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
        HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
        HeadlessGbaLinkedSessionInputScript::default(),
        HeadlessGbaLinkedSessionJoybusBootstrap::default(),
        HeadlessGbaLinkedSessionJoybusModeScript::default(),
        HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
        HeadlessGbaLinkedSessionJoybusPacketScript::default(),
    )
}

fn build_gba_linked_session_command(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    output_detail: HeadlessAppOutputDetail,
    program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles,
    program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles,
    cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles,
    cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    input_script: HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
) -> HeadlessAppCommand {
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
    }
}

fn build_gba_linked_session_html_command(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    output_detail: HeadlessAppOutputDetail,
    program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles,
    program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles,
    cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles,
    cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    input_script: HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
    html_viewer_output_file_path: String,
    open_html_viewer_after_render: bool,
) -> HeadlessAppCommand {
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
    }
}

fn build_gba_linked_session_bitmap_command(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    output_detail: HeadlessAppOutputDetail,
    program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles,
    program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles,
    cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles,
    cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    input_script: HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
    bitmap_output_file_path: String,
) -> HeadlessAppCommand {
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
    }
}

fn build_gba_linked_session_artifact_command(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    output_detail: HeadlessAppOutputDetail,
    program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles,
    program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles,
    cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles,
    cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    input_script: HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
    html_viewer_output_file_path: String,
    open_html_viewer_after_render: bool,
    bitmap_output_file_path: String,
) -> HeadlessAppCommand {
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
    }
}

#[cfg(test)]
#[path = "headless_app_command_tests.rs"]
mod tests;
